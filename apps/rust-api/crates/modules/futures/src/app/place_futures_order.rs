use crate::domain::errors;
use chrono::{DateTime, Utc};
use oxb_kernel_core::validate::invalid;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::{ConstraintKind, DbError};
use oxb_mod_ledger_port::{Amount, Book, EntryKind, NewHold, WalletType};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::projector::reject_and_release;
use super::streams::Outbox;
use super::{FuturesOrder, UseCases};
use crate::domain::position::fee_on;
use crate::domain::{
    ANSWER_TIMEOUT, Checked, EngineOrder, MAX_ORDER_ID, MarginOrder, Market, OrderKind,
    OrderRequest, OrderStatus, OrderType, Outcome, PlaceResult, PositionSide, Side, TimeInForce,
    WorkingType, bookless_reason, hold_reference, order_side_for_mode, place_result,
};
use crate::infra::{self, NewOrderRow, OrderRow};

/// What `placeFuturesOrder` returns: the order, and whether the engine answered within the
/// timeout (else 202 with the order to poll, XAP-5).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceFuturesOrder {
    pub order: FuturesOrder,
    pub answered: bool,
}

/// What `placeFuturesOrder` takes.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceFuturesOrderInput {
    pub member_id: Uuid,
    pub symbol: String,
    pub request: OrderRequest,
    pub client_order_id: Option<String>,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
}

impl PlaceFuturesOrderInput {
    /// The canonical original request (XAP-40) of this input; `asked_reduce_only` is the caller's
    /// `reduceOnly` before hedge mode derives it.
    fn original(&self, asked_reduce_only: bool, side: PositionSide) -> serde_json::Value {
        infra::order_request::canonical(
            &self.symbol,
            &self.request,
            asked_reduce_only,
            side,
            self.client_order_id.as_deref(),
        )
    }
}

fn text(d: Option<Decimal>) -> Option<String> {
    d.map(|d| d.normalize().to_string())
}

/// Whether a legacy order (stored before the canonical original request, XAP-40) is the same
/// request as `input` on `side` (XAP-2, RSK-53), its attached TP/SL stop prices (`attached`: the
/// stored take-profit and stop-loss, FUT-8) included. Its stored quantity is the admitted one, so
/// an original that admission clipped does not compare equal: it conflicts and is never turned
/// into a new attempt.
fn same_legacy_request(
    row: &OrderRow,
    input: &PlaceFuturesOrderInput,
    side: PositionSide,
    attached: (Option<Decimal>, Option<Decimal>),
) -> bool {
    let r = &input.request;
    let eq = |stored: &Option<String>, given: Option<Decimal>| {
        stored.as_deref().and_then(|s| s.parse::<Decimal>().ok()) == given
    };
    let tif = match r.order_type {
        OrderType::Limit | OrderType::StopLimit => {
            Some(r.time_in_force.unwrap_or(TimeInForce::Gtc).as_str())
        }
        _ => None,
    };
    let quantity = if r.close_position {
        Some(Decimal::ZERO)
    } else {
        r.quantity
    };
    row.symbol == input.symbol
        && row.side == r.side.as_str()
        && row.order_type == r.order_type.as_str()
        && row.time_in_force.as_deref() == tif
        && eq(&row.price, r.price)
        && eq(&row.stop_price, r.stop_price)
        && row.working_type.as_deref() == r.watching().map(WorkingType::as_str)
        && row.close_position == r.close_position
        && row.reduce_only == r.is_reduce_only()
        && row.quantity.parse::<Decimal>().ok() == quantity
        && row.client_order_id == input.client_order_id
        && row.position_side == side.as_str()
        && attached == (r.take_profit_price, r.stop_loss_price)
}

/// The position side of an order in the member's mode (RSK-53), and the request as hedge mode
/// reads it: an order that closes its side is reduce-only. In one-way mode `positionSide` is
/// absent or `BOTH`; in hedge mode it is `LONG` or `SHORT` and `reduceOnly` is not given. A
/// conditional order, `closePosition` and attached TP/SL work on the side's position (FUT-3,
/// FUT-7, FUT-8): a TP/SL or `closePosition` order that does not close its side is refused by the
/// admission like any reduce-only order on a flat or same-side position (`REDUCE_ONLY_REJECTED`).
pub(super) fn hedge_request(
    request: &mut OrderRequest,
    dual_side: bool,
    asked: Option<PositionSide>,
) -> Result<PositionSide, AppError> {
    let Some(side) = order_side_for_mode(dual_side, asked) else {
        let message = if dual_side {
            "hedge mode: LONG or SHORT (RSK-53)"
        } else {
            "one-way mode: absent or BOTH (RSK-53)"
        };
        return Err(invalid("body.positionSide", message));
    };
    if !side.is_hedge() {
        return Ok(side);
    }
    if request.reduce_only {
        return Err(invalid(
            "body.reduceOnly",
            "not used in hedge mode: an order that closes its position side is reduce-only (RSK-53)",
        ));
    }
    request.reduce_only = side.closes(request.side);
    Ok(side)
}

impl UseCases {
    /// Places a member's perp order (FUT-3..5, FUT-8, FUT-9, FUT-11, FUT-12, FUT-18, XAP-2,
    /// XAP-5): the filters, then in one transaction the admission against the member's position
    /// and free collateral, the order row and its margin hold (with the rows and holds of its
    /// attached TP/SL), then for a `limit` / `market` order the place command on the symbol's perp
    /// shard (`PlaceUntil` its deadline) and the wait for its event record; a conditional order
    /// stays `untriggered` for the risk service (FUT-19). No answer within the timeout, or an
    /// append whose outcome is unknown → the `pending` order with `answered = false`, its hold
    /// kept (the projector or the sweep ends it). A repeated key returns the order as it is now.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, `MARKET_HALTED`, `MARKET_REDUCE_ONLY`, `VALIDATION_FAILED`,
    /// `INVALID_TICK`, `INVALID_LOT`, `MIN_NOTIONAL`, `PRICE_BAND`, `NO_MARK_PRICE`,
    /// `REDUCE_ONLY_REJECTED`, `WOULD_IMMEDIATELY_TRIGGER`, `LEVERAGE_TOO_HIGH`,
    /// `INSUFFICIENT_MARGIN`, `IDEMPOTENCY_CONFLICT`, `ENGINE_BUSY`, `ENGINE_UNAVAILABLE` (before
    /// the order is written), a database error.
    pub async fn place_futures_order(
        &self,
        input: PlaceFuturesOrderInput,
    ) -> Result<PlaceFuturesOrder, AppError> {
        self.place_futures_order_on(input, None).await
    }

    /// [`UseCases::place_futures_order`] with the `positionSide` the member asked for (RSK-53):
    /// `None` or `both` in one-way mode, `long` or `short` in hedge mode (else
    /// `VALIDATION_FAILED` on `body.positionSide`). A hedge order trades the position of its side
    /// and, when it closes it, is reduce-only.
    ///
    /// # Errors
    /// As [`UseCases::place_futures_order`].
    pub async fn place_futures_order_on(
        &self,
        mut input: PlaceFuturesOrderInput,
        position_side: Option<PositionSide>,
    ) -> Result<PlaceFuturesOrder, AppError> {
        let dual_side = infra::hedge::dual_side(self.db.conn(), input.member_id).await?;
        let asked_reduce_only = input.request.reduce_only;
        let side = hedge_request(&mut input.request, dual_side, position_side)?;
        let input = input;
        let original = input.original(asked_reduce_only, side);
        if let Some(found) = self.repeat(&input, side, &original).await? {
            return Ok(found);
        }
        let market = self.market(&input.symbol).await?;
        let r = &input.request;
        r.require_stop_price()?;
        Self::ensure_trading(&market, r.is_reduce_only())?;
        let shard = self.shard_of(&market.symbol)?;
        let reference = self.mark_ticks(&market).await?.map(|t| market.price(t));
        let checked = r.check(&market, reference)?;
        if let (Some(stop), Some(working)) = (checked.stop_ticks, r.watching()) {
            self.ensure_not_triggered(&market, r.order_type, r.side, working, stop)
                .await?;
        }
        if r.order_type.is_conditional() {
            let (id, _) = match self
                .insert_with_hold(
                    &input,
                    &market,
                    shard,
                    checked,
                    (dual_side, side),
                    (None, &original),
                )
                .await
            {
                Ok(placed) => placed,
                Err(Insert::Failed(e)) => return Err(e),
                Err(Insert::Taken) => return self.on_taken(&input, side, &original).await,
            };
            let order: FuturesOrder = infra::order(self.db.conn(), input.member_id, id)
                .await?
                .ok_or_else(|| AppError::internal("placed order vanished"))?
                .into();
            self.notify(id).await;
            return Ok(PlaceFuturesOrder {
                order,
                answered: true,
            });
        }
        self.ensure_not_busy(shard).await?;
        self.ensure_open(shard, &market).await?;

        let deadline = self.place_deadline()?;
        let (id, lots) = match self
            .insert_with_hold(
                &input,
                &market,
                shard,
                checked,
                (dual_side, side),
                (Some(deadline), &original),
            )
            .await
        {
            Ok(placed) => placed,
            Err(Insert::Failed(e)) => return Err(e),
            Err(Insert::Taken) => return self.on_taken(&input, side, &original).await,
        };
        let order_id = u64::try_from(id).map_err(AppError::internal)?;
        let order = EngineOrder {
            id: order_id,
            member: input.member_id,
            side: input.request.side,
            kind: OrderKind::Limit {
                ticks: checked.ticks,
                lots,
                tif: checked.tif,
            },
            deadline_ms: Some(
                u64::try_from(deadline.timestamp_millis()).map_err(AppError::internal)?,
            ),
        };
        let pending = |stored: FuturesOrder| PlaceFuturesOrder {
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
                // FUT-12: the outcome of a failed append is unknown (a lost ack may follow a stored
                // command), so the hold stays and the order stays `pending`: the projector ends it
                // if the command is on the log, the sweep of stale pending orders if it is not.
                tracing::warn!(order = id, error = %e, "futures: place append outcome unknown");
                return Ok(pending(self.stored(input.member_id, id).await?));
            }
        };
        // The projector stores it too (`OrderAccepted`); the sweep ends a `pending` order whose
        // bookless record came before this write (FUT-12).
        if let Err(e) = infra::set_command_seq(
            self.db.conn(),
            id,
            i64::try_from(seq).map_err(AppError::internal)?,
        )
        .await
        {
            tracing::warn!(order = id, error = %e, "futures: command sequence not stored");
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
                tracing::warn!(order = id, error = %e, "futures: answer not read");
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
        Ok(PlaceFuturesOrder {
            order: stored.answered(&market, &result, self.clock.now()),
            answered: true,
        })
    }

    /// The deadline of a place command written now (FUT-12): now plus `FUTURES_PLACE_TTL_S`, to
    /// the millisecond the command carries, so the order row and the command hold the same
    /// instant.
    fn place_deadline(&self) -> Result<DateTime<Utc>, AppError> {
        let ttl = chrono::Duration::from_std(self.engine.place_ttl).map_err(AppError::internal)?;
        let at = (self.clock.now() + ttl).timestamp_millis();
        DateTime::from_timestamp_millis(at)
            .ok_or_else(|| AppError::internal("place deadline out of range"))
    }

    /// The stored order `id` of `member`.
    async fn stored(&self, member: Uuid, id: i64) -> Result<FuturesOrder, AppError> {
        Ok(infra::order(self.db.conn(), member, id)
            .await?
            .ok_or_else(|| AppError::internal("placed order vanished"))?
            .into())
    }

    /// The order of a repeated key, or `IDEMPOTENCY_CONFLICT` for another payload under it.
    async fn repeat(
        &self,
        input: &PlaceFuturesOrderInput,
        side: PositionSide,
        original: &serde_json::Value,
    ) -> Result<Option<PlaceFuturesOrder>, AppError> {
        let Some(row) =
            infra::order_by_key(self.db.conn(), input.member_id, &input.idempotency_key).await?
        else {
            return Ok(None);
        };
        // XAP-40: a new order is compared with its canonical original request, a legacy one with
        // its stored fields
        let same =
            if let Some(stored) = infra::order_request::stored(self.db.conn(), row.id).await? {
                &stored == original
            } else {
                // the attached TP/SL are stored under the key with `:tp` / `:sl` (FUT-8)
                let mut attached = [None, None];
                for (slot, suffix) in attached.iter_mut().zip(["tp", "sl"]) {
                    let key = format!("{}:{suffix}", input.idempotency_key);
                    *slot = infra::order_by_key(self.db.conn(), input.member_id, &key)
                        .await?
                        .filter(|child| child.parent_order_id == Some(row.id))
                        .and_then(|child| child.stop_price)
                        .and_then(|p| p.parse::<Decimal>().ok());
                }
                same_legacy_request(&row, input, side, (attached[0], attached[1]))
            };
        if !same {
            return Err(errors::order_key_reused());
        }
        let order = FuturesOrder::from(row);
        let answered = order.status != OrderStatus::Pending;
        Ok(Some(PlaceFuturesOrder { order, answered }))
    }

    /// The admission (FUT-9, RSK-7), the `pending` order row and its hold, in one transaction
    /// under the member's position row lock (the position of the order's side, the mode row
    /// share-locked, RSK-53). Returns the order id and its admitted lots.
    async fn insert_with_hold(
        &self,
        input: &PlaceFuturesOrderInput,
        market: &Market,
        shard: u32,
        checked: Checked,
        (dual_side, position_side): (bool, PositionSide),
        (place_deadline, original): (Option<DateTime<Utc>>, &serde_json::Value),
    ) -> Result<(i64, u64), Insert> {
        let spec = risk_spec(market)?;
        let mut tx = self.db.begin().await.map_err(AppError::from)?;
        if infra::hedge::share_dual_side(&mut tx, input.member_id)
            .await
            .map_err(AppError::from)?
            != dual_side
        {
            return Err(invalid(
                "body.positionSide",
                "the position mode changed: send the order again (RSK-53)",
            )
            .into());
        }
        let default_leverage =
            i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        let row = super::hedge::lock_side(
            &mut tx,
            input.member_id,
            market,
            position_side,
            default_leverage,
        )
        .await?;
        let position = position_of(&row)?;
        let free = self
            .funds
            .available(&mut tx, input.member_id, market.settle_asset_id)
            .await?;
        let r = &input.request;
        let reduce_only = r.is_reduce_only();
        let conditional = r.order_type.is_conditional();
        if r.order_type.is_tp_sl()
            && infra::has_position_tp_sl(
                &mut tx,
                input.member_id,
                &market.symbol,
                r.order_type.as_str(),
                position_side.as_str(),
            )
            .await
            .map_err(AppError::from)?
        {
            return Err(invalid(
                "body.type",
                "the position already has one of this type: cancel it first (FUT-8)",
            )
            .into());
        }
        let admitted = self.risk.admit(
            &spec,
            &position,
            &MarginOrder {
                side: r.side,
                ticks: checked.ticks,
                lots: if r.close_position {
                    position.lots()
                } else {
                    checked.lots
                },
                reduce_only,
            },
            free,
        )?;
        let id = infra::next_order_id(&mut tx)
            .await
            .map_err(AppError::from)?;
        let order_id = u64::try_from(id).map_err(AppError::internal)?;
        if order_id > MAX_ORDER_ID {
            return Err(AppError::internal("futures order ids exhausted").into());
        }
        // a conditional order keeps the asked size: it is resized when it fires (FUT-4)
        let quantity = if conditional {
            market.quantity(checked.lots)
        } else {
            market.quantity(admitted.lots)
        };
        let leverage = i32::try_from(position.leverage).map_err(AppError::internal)?;
        infra::insert_order(
            &mut tx,
            &NewOrderRow {
                id,
                member_id: input.member_id,
                symbol: &market.symbol,
                side: r.side.as_str(),
                order_type: r.order_type.as_str(),
                time_in_force: match r.order_type {
                    OrderType::Limit | OrderType::StopLimit => Some(checked.tif.as_str()),
                    _ => None,
                },
                price: text(r.price),
                quantity: quantity.to_string(),
                reduce_only,
                leverage,
                margin_price_ticks: i64::try_from(checked.ticks).map_err(AppError::internal)?,
                client_order_id: input.client_order_id.as_deref(),
                idempotency_key: &input.idempotency_key,
                hold_amount: admitted.hold.to_string(),
                shard: i32::try_from(shard).map_err(AppError::internal)?,
                status: if conditional {
                    "untriggered"
                } else {
                    "pending"
                },
                stop_price: text(r.stop_price),
                working_type: r.watching().map(WorkingType::as_str),
                close_position: r.close_position,
                parent_order_id: None,
                position_side: position_side.as_str(),
                now: self.clock.now(),
                place_deadline,
                original_request: Some(original.clone()),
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
        self.hold_for(&mut tx, input.member_id, market, id, admitted.hold)
            .await?;
        for (order_type, stop) in [
            (OrderType::TakeProfit, checked.take_profit_ticks),
            (OrderType::StopLoss, checked.stop_loss_ticks),
        ] {
            let Some(stop) = stop else { continue };
            self.insert_attached(
                &mut tx,
                input,
                market,
                (id, shard, leverage, checked.lots, position_side),
                order_type,
                stop,
            )
            .await?;
        }
        tx.commit().await.map_err(AppError::from)?;
        Ok((id, admitted.lots))
    }

    /// A unique violation on insert: the same key raced in (its first result), or the client
    /// order id is taken by an open order.
    async fn on_taken(
        &self,
        input: &PlaceFuturesOrderInput,
        side: PositionSide,
        original: &serde_json::Value,
    ) -> Result<PlaceFuturesOrder, AppError> {
        if let Some(found) = self.repeat(input, side, original).await? {
            return Ok(found);
        }
        Err(invalid(
            "body.clientOrderId",
            "already used by an open order",
        ))
    }

    /// Rejects an order whose command never reached a book and releases its hold; its attached
    /// TP/SL expire (FUT-8, FUT-12).
    pub(crate) async fn reject_unsent(&self, id: i64, reason: &str) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let mut outbox = Outbox::default();
        reject_and_release(
            self.funds.as_ref(),
            &mut tx,
            &mut outbox,
            id,
            reason,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        Ok(())
    }

    /// `WOULD_IMMEDIATELY_TRIGGER` when the newest price of `working` already meets the stop
    /// price of a conditional order of `order_type` on `side` (FUT-9): the mark (RSK-8), or the
    /// last trade price. Nothing to compare before the first price.
    async fn ensure_not_triggered(
        &self,
        market: &Market,
        order_type: OrderType,
        side: Side,
        working: WorkingType,
        stop: u64,
    ) -> Result<(), AppError> {
        let price = match working {
            WorkingType::Mark => self.feeds.mark(&market.symbol).await?,
            WorkingType::Last => market.last_price.and_then(|p| market.ticks(p)),
        };
        if price.is_some_and(|p| order_type.fires(side, p, stop)) {
            return Err(errors::would_immediately_trigger());
        }
        Ok(())
    }

    /// Holds `amount` of the member's free collateral for order `id` (LED-10).
    async fn hold_for(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        member: Uuid,
        market: &Market,
        id: i64,
        amount: i128,
    ) -> Result<(), AppError> {
        if amount <= 0 {
            return Ok(());
        }
        let order_id = u64::try_from(id).map_err(AppError::internal)?;
        let hold_id = self
            .funds
            .hold(
                tx,
                &NewHold {
                    member_id: member,
                    asset_id: market.settle_asset_id,
                    book: Book::Real,
                    wallet_type: WalletType::Futures,
                    amount: Amount::from_minor(amount),
                    idempotency_key: format!("futures:order:{order_id}:hold"),
                    kind: EntryKind::Trade,
                    reference: Some(hold_reference(order_id)),
                },
            )
            .await
            .map_err(|e| {
                if e.code() == codes::INSUFFICIENT_FUNDS {
                    errors::order_margin_not_covered()
                } else {
                    e
                }
            })?;
        infra::set_hold(tx, id, hold_id).await?;
        Ok(())
    }

    /// The row and hold of a TP/SL attached to order `parent` (FUT-8): the opposite side, the
    /// parent's size and position side (RSK-53), reduce-only market at trigger, watching what the
    /// parent watches (else the mark), its margin the taker fee at the slippage cap around its
    /// stop price (RSK-7).
    async fn insert_attached(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        input: &PlaceFuturesOrderInput,
        market: &Market,
        (parent, shard, leverage, lots, position_side): (i64, u32, i32, u64, PositionSide),
        order_type: OrderType,
        stop: u64,
    ) -> Result<(), AppError> {
        let r = &input.request;
        let side = r.side.opposite();
        let cap = market
            .market_cap(side, market.price(stop))
            .ok_or_else(errors::order_too_large)?;
        let value = market
            .spec()
            .map_err(|e| AppError::internal(format!("{}: {e}", market.symbol)))?
            .value(cap, lots)
            .ok_or_else(|| AppError::internal("futures: notional overflow"))?;
        let hold = fee_on(value, market.taker_fee_bps)
            .ok_or_else(|| AppError::internal("futures: fee overflow"))?;
        let id = infra::next_order_id(tx).await?;
        let suffix = if order_type == OrderType::TakeProfit {
            "tp"
        } else {
            "sl"
        };
        infra::insert_order(
            tx,
            &NewOrderRow {
                id,
                member_id: input.member_id,
                symbol: &market.symbol,
                side: side.as_str(),
                order_type: order_type.as_str(),
                time_in_force: None,
                price: None,
                quantity: market.quantity(lots).to_string(),
                reduce_only: true,
                leverage,
                margin_price_ticks: i64::try_from(cap).map_err(AppError::internal)?,
                client_order_id: None,
                idempotency_key: &format!("{}:{suffix}", input.idempotency_key),
                hold_amount: hold.to_string(),
                shard: i32::try_from(shard).map_err(AppError::internal)?,
                status: "untriggered",
                stop_price: Some(market.price(stop).normalize().to_string()),
                working_type: Some(r.watching().unwrap_or(WorkingType::Mark).as_str()),
                close_position: false,
                parent_order_id: Some(parent),
                position_side: position_side.as_str(),
                now: self.clock.now(),
                place_deadline: None,
                original_request: None,
            },
        )
        .await?;
        self.hold_for(tx, input.member_id, market, id, hold).await
    }

    /// Sends the `orders` frame of a new untriggered order and of its attached TP/SL (FUT-17).
    async fn notify(&self, id: i64) {
        let sent = async {
            let mut tx = self.db.begin().await?;
            let mut outbox = Outbox::default();
            super::triggers::queue(&mut tx, &mut outbox, id).await?;
            for child in infra::untriggered_children(&mut tx, id).await? {
                super::triggers::queue(&mut tx, &mut outbox, child).await?;
            }
            tx.commit().await?;
            outbox.send(&self.realtime).await;
            Ok::<_, AppError>(())
        };
        if let Err(e) = sent.await {
            tracing::warn!(order = id, error = %e, "futures: order frame not sent");
        }
    }
}

/// Why the order row and hold were not written.
enum Insert {
    /// A unique index refused the row.
    Taken,
    /// Anything else, the admission's refusals included.
    Failed(AppError),
}

impl From<AppError> for Insert {
    fn from(e: AppError) -> Self {
        Self::Failed(e)
    }
}

/// Whether a database error is a unique violation.
fn is_unique(e: &DbError) -> bool {
    e.constraint_kind() == Some(ConstraintKind::Unique)
}
