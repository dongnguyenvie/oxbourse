use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError, codes};
use oxb_kernel_db::{ConstraintKind, DbError};
use oxb_mod_ledger_port::{Amount, Book, EntryKind, NewHold, WalletType};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::projector::reject_and_release;
use super::{SpotOrder, UseCases};
use crate::domain::{
    ANSWER_TIMEOUT, EngineOrder, HoldAsset, Market, OrderRequest, OrderStatus, OrderType, Outcome,
    PlaceResult, bookless_reason, hold_reference, place_result,
};
use crate::infra::{self, NewOrderRow, OrderRow};

/// What `placeSpotOrder` returns: the order, and whether the engine answered within the timeout
/// (else 202 with the order to poll, XAP-5).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceSpotOrder {
    pub order: SpotOrder,
    pub answered: bool,
}

/// What `placeSpotOrder` takes.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceSpotOrderInput {
    pub member_id: Uuid,
    pub symbol: String,
    pub request: OrderRequest,
    pub client_order_id: Option<String>,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
}

fn text(d: Option<Decimal>) -> Option<String> {
    d.map(|d| d.normalize().to_string())
}

/// Whether a stored order is the same request as `input` (XAP-2: a repeat returns the first
/// result, another payload under the key is a conflict).
fn same_request(row: &OrderRow, input: &PlaceSpotOrderInput) -> bool {
    let r = &input.request;
    let eq = |stored: &Option<String>, given: Option<Decimal>| {
        stored.as_deref().and_then(|s| s.parse::<Decimal>().ok()) == given
    };
    row.symbol == input.symbol
        && row.side == r.side.as_str()
        && row.order_type == r.order_type.as_str()
        && row.time_in_force.as_deref() == r.time_in_force.map(|t| t.as_str())
        && eq(&row.price, r.price)
        && eq(&row.quantity, r.quantity)
        && eq(&row.quote_quantity, r.quote_quantity)
        && row.client_order_id == input.client_order_id
}

impl UseCases {
    /// Places a member order (SPT-3, SPT-11, SPT-14, XAP-2, XAP-5): the filters, then in one
    /// transaction the `pending` order row and its worst-case hold, then the place command on the
    /// symbol's shard, then the wait for its event record. The engine's answer is the result
    /// (status `rejected` for an engine reject, with its reason); none within the timeout, or an
    /// append whose outcome is unknown → the `pending` order with `answered = false`, its hold kept
    /// (the projector or the sweep ends it). A repeated key returns the order as it is now.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, `MARKET_HALTED`, `VALIDATION_FAILED`, `INVALID_TICK`, `INVALID_LOT`,
    /// `MIN_NOTIONAL`, `PRICE_BAND`, `INSUFFICIENT_FUNDS`, `IDEMPOTENCY_CONFLICT`, `ENGINE_BUSY`,
    /// `ENGINE_UNAVAILABLE` (before the order is written), a database error.
    pub async fn place_spot_order(
        &self,
        input: PlaceSpotOrderInput,
    ) -> Result<PlaceSpotOrder, AppError> {
        if let Some(found) = self.repeat(&input).await? {
            return Ok(found);
        }
        let market = self.market(&input.symbol).await?;
        Self::ensure_trading(&market)?;
        let shard = self.shard_of(&market.symbol)?;
        let spec = market
            .spec()
            .map_err(|e| AppError::internal(format!("{}: {e}", market.symbol)))?;
        let checked = input.request.check(&market, &spec)?;
        self.ensure_not_busy(shard).await?;
        self.ensure_open(shard, &market).await?;

        let hold_asset_id = match checked.hold_asset {
            HoldAsset::Base => market.base_asset_id,
            HoldAsset::Quote => market.quote_asset_id,
        };
        let hold_amount =
            Amount::from_minor(i128::try_from(checked.hold_amount).map_err(|_| {
                AppError::bad_request(codes::INVALID_LOT, "the order is too large")
            })?);
        let deadline = self.place_deadline()?;
        let id = match self
            .insert_with_hold(&input, &market, shard, hold_asset_id, hold_amount, deadline)
            .await
        {
            Ok(id) => id,
            Err(Insert::Failed(e)) => return Err(e),
            Err(Insert::Taken) => return self.on_taken(&input).await,
        };
        let order_id = u64::try_from(id).map_err(AppError::internal)?;

        let order = EngineOrder {
            id: order_id,
            member: input.member_id,
            side: input.request.side,
            kind: checked.kind,
            deadline_ms: u64::try_from(deadline.timestamp_millis()).map_err(AppError::internal)?,
        };
        let pending = |stored: SpotOrder| PlaceSpotOrder {
            order: stored,
            answered: false,
        };
        let seq = match self
            .engine
            .matching
            .place(shard, &market.symbol, &order)
            .await
        {
            Ok(seq) => seq,
            Err(e) => {
                // SPT-14: the outcome of a failed append is unknown (a lost ack may follow a stored
                // command), so the hold stays and the order stays `pending`: the projector ends it
                // if the command is on the log, the sweep of stale pending orders if it is not.
                tracing::warn!(order = id, err = %e, "spot: place append outcome unknown");
                return Ok(pending(self.stored(input.member_id, id).await?));
            }
        };
        // The projector stores it too (`OrderAccepted`); the sweep ends a `pending` order whose
        // bookless record came before this write (SPT-14).
        if let Err(e) = infra::set_command_seq(
            self.db.conn(),
            id,
            i64::try_from(seq).map_err(AppError::internal)?,
        )
        .await
        {
            tracing::warn!(order = id, err = %e, "spot: command sequence not stored");
        }

        let stored = self.stored(input.member_id, id).await?;
        let batch = match self
            .engine
            .matching
            .answer(shard, seq, ANSWER_TIMEOUT)
            .await
        {
            Ok(Some(batch)) => batch,
            Ok(None) => return Ok(pending(stored)),
            Err(e) => {
                tracing::warn!(order = id, err = %e, "spot: answer not read");
                return Ok(pending(stored));
            }
        };
        let result = match bookless_reason(&batch.outcome) {
            None => match &batch.outcome {
                Outcome::Events(events) => place_result(order_id, events),
                _ => return Ok(pending(stored)),
            },
            Some(reason) => {
                self.reject_unsent(id, reason).await?;
                PlaceResult {
                    status: OrderStatus::Rejected,
                    reject_reason: Some(reason),
                    filled: 0,
                    quote: 0,
                }
            }
        };
        Ok(PlaceSpotOrder {
            order: stored.answered(&market, &result, self.clock.now()),
            answered: true,
        })
    }

    /// The order of a repeated key, or `IDEMPOTENCY_CONFLICT` for another payload under it.
    async fn repeat(
        &self,
        input: &PlaceSpotOrderInput,
    ) -> Result<Option<PlaceSpotOrder>, AppError> {
        let Some(row) =
            infra::order_by_key(self.db.conn(), input.member_id, &input.idempotency_key).await?
        else {
            return Ok(None);
        };
        if !same_request(&row, input) {
            return Err(AppError::conflict(
                codes::IDEMPOTENCY_CONFLICT,
                "this Idempotency-Key was used for another order",
            ));
        }
        let order = SpotOrder::from(row);
        let answered = order.status != OrderStatus::Pending;
        Ok(Some(PlaceSpotOrder { order, answered }))
    }

    /// The `pending` order row and its hold, in one transaction (SPT-11).
    async fn insert_with_hold(
        &self,
        input: &PlaceSpotOrderInput,
        market: &Market,
        shard: u32,
        hold_asset_id: Uuid,
        hold_amount: Amount,
        place_deadline: DateTime<Utc>,
    ) -> Result<i64, Insert> {
        let mut tx = self.db.begin().await.map_err(AppError::from)?;
        let id = infra::next_order_id(&mut tx)
            .await
            .map_err(AppError::from)?;
        let order_id = u64::try_from(id).map_err(AppError::internal)?;
        let r = &input.request;
        infra::insert_order(
            &mut tx,
            &NewOrderRow {
                id,
                member_id: input.member_id,
                symbol: &market.symbol,
                side: r.side.as_str(),
                order_type: r.order_type.as_str(),
                time_in_force: match r.order_type {
                    OrderType::Limit => Some(
                        r.time_in_force
                            .unwrap_or(crate::domain::TimeInForce::Gtc)
                            .as_str(),
                    ),
                    OrderType::Market => None,
                },
                price: text(r.price),
                quantity: text(r.quantity),
                quote_quantity: text(r.quote_quantity),
                client_order_id: input.client_order_id.as_deref(),
                idempotency_key: &input.idempotency_key,
                hold_asset_id,
                hold_amount: hold_amount.minor().to_string(),
                shard: i32::try_from(shard).map_err(AppError::internal)?,
                now: self.clock.now(),
                place_deadline,
            },
        )
        .await
        .map_err(|e| {
            if is_unique(&e) {
                Insert::Taken
            } else {
                Insert::Failed(e.into())
            }
        })?;
        let hold_id = self
            .funds
            .hold(
                &mut tx,
                &NewHold {
                    member_id: input.member_id,
                    asset_id: hold_asset_id,
                    book: Book::Real,
                    wallet_type: WalletType::Spot,
                    amount: hold_amount,
                    idempotency_key: format!("spot:order:{order_id}:hold"),
                    kind: EntryKind::Trade,
                    reference: Some(hold_reference(order_id)),
                },
            )
            .await?;
        infra::set_hold(&mut tx, id, hold_id)
            .await
            .map_err(AppError::from)?;
        tx.commit().await.map_err(AppError::from)?;
        Ok(id)
    }

    /// A unique violation on insert: the same key raced in (its first result), or the client
    /// order id is taken by an open order.
    async fn on_taken(&self, input: &PlaceSpotOrderInput) -> Result<PlaceSpotOrder, AppError> {
        if let Some(found) = self.repeat(input).await? {
            return Ok(found);
        }
        Err(AppError::validation([FieldError::new(
            "body.clientOrderId",
            "already used by an open order",
        )]))
    }

    /// The deadline of a place command written now (SPT-14): now plus `SPOT_PLACE_TTL_S`, to the
    /// millisecond the command carries, so the order row and the command hold the same instant.
    fn place_deadline(&self) -> Result<DateTime<Utc>, AppError> {
        let ttl = chrono::Duration::from_std(self.engine.place_ttl).map_err(AppError::internal)?;
        let at = (self.clock.now() + ttl).timestamp_millis();
        DateTime::from_timestamp_millis(at)
            .ok_or_else(|| AppError::internal("place deadline out of range"))
    }

    /// Rejects an order whose command reached no book and releases its hold (SPT-14).
    async fn reject_unsent(&self, id: i64, reason: &str) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        reject_and_release(&*self.funds, &mut tx, id, reason, self.clock.now()).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The stored order `id` of `member`.
    async fn stored(&self, member: Uuid, id: i64) -> Result<SpotOrder, AppError> {
        Ok(infra::order(self.db.conn(), member, id)
            .await?
            .ok_or_else(|| AppError::internal("placed order vanished"))?
            .into())
    }
}

/// Why the order row and hold were not written.
enum Insert {
    /// A unique index refused the row.
    Taken,
    /// Anything else, the hold's `INSUFFICIENT_FUNDS` included.
    Failed(AppError),
}

impl From<AppError> for Insert {
    fn from(e: AppError) -> Self {
        Self::Failed(e)
    }
}

/// Whether a database error is a unique violation.
pub(crate) fn is_unique(e: &DbError) -> bool {
    e.constraint_kind() == Some(ConstraintKind::Unique)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: placeSpotOrder rules (SPT-3, SPT-11, XAP-2, XAP-5)"]
    fn place_spot_order_rules() {}
}
