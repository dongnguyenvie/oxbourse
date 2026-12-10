//! `placeBinaryOrder` (BIN-10, BIN-11, BIN-15): a stake on a round, accepted only while the round is
//! open, within the symbol's limits and the round's exposure limit; the stake moves from the
//! member's `binary` wallet to `binary_pool` in one `binary_stake` entry.

use oxb_kernel_core::{AppError, FieldError, ids};
use oxb_kernel_db::in_tx;
use oxb_mod_ledger_port::Book;
use uuid::Uuid;

use super::{NewOrder, OrderRow, StakeEntry, UseCases};
use crate::domain::errors;
use crate::domain::orders::{self, Side};
use crate::domain::rounds::RoundStatus;

/// What `placeBinaryOrder` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceBinaryOrder {
    pub member_id: Uuid,
    /// The symbol code, e.g. `BTC-USDT-1M`; it must be the round's symbol.
    pub symbol: String,
    pub round_id: Uuid,
    pub side: Side,
    /// Minor units of the quote asset.
    pub stake: i128,
    /// The book of the active mode (PAP-7).
    pub book: Book,
    /// The member's key for this order (LED-20).
    pub idempotency_key: String,
}

/// What `placeBinaryOrder` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedBinaryOrder {
    pub order: OrderRow,
    /// True when the key was used before with the same order: nothing was written (LED-20).
    pub replayed: bool,
    /// The `binary.order` sequence taken for a new order (XAP-21), `None` on a replay.
    seq: Option<i64>,
}

/// The same order as the stored one (LED-20): else the key is in conflict.
fn same_order(input: &PlaceBinaryOrder, row: &OrderRow) -> bool {
    row.round_id == input.round_id
        && row.symbol_code == input.symbol
        && row.side == input.side
        && row.stake == input.stake
        && row.book == input.book
}

impl UseCases {
    /// Places a stake. Idempotent per member and key; a stake cannot be cancelled (BIN-11).
    ///
    /// # Errors
    /// `VALIDATION_FAILED` (stake ≤ 0), `NOT_FOUND` (round, or round of another symbol),
    /// `ROUND_NOT_OPEN`, `STAKE_OUT_OF_LIMITS`, `BINARY_EXPOSURE_LIMIT`, `INSUFFICIENT_FUNDS`,
    /// `IDEMPOTENCY_CONFLICT`, a database error.
    pub async fn place_binary_order(
        &self,
        input: PlaceBinaryOrder,
    ) -> Result<PlacedBinaryOrder, AppError> {
        if input.stake <= 0 {
            return Err(AppError::validation([FieldError::new(
                "body.stake",
                "expected a stake > 0",
            )]));
        }
        let now = self.clock.now();
        let asset = self.ledger.asset(self.db.conn()).await?;
        let (orders, ledger, views) =
            (self.orders.clone(), self.ledger.clone(), self.views.clone());
        let placed = in_tx(&self.db, |tx| {
            Box::pin(async move {
                let replay = |row: OrderRow| {
                    if same_order(&input, &row) {
                        Ok(PlacedBinaryOrder {
                            order: row,
                            replayed: true,
                            seq: None,
                        })
                    } else {
                        Err(errors::idempotency_conflict())
                    }
                };
                if let Some(row) = orders
                    .find_order(tx.conn(), input.member_id, &input.idempotency_key)
                    .await?
                {
                    return replay(row);
                }
                let round = orders
                    .lock_round(tx, input.round_id, input.book)
                    .await?
                    .filter(|r| r.symbol_code == input.symbol)
                    .ok_or_else(|| AppError::not_found("round not found"))?;
                if round.status != RoundStatus::Open.as_str()
                    || !round.symbol_enabled
                    || now >= round.locks_at
                {
                    return Err(errors::round_not_open());
                }
                orders::check_stake(input.stake, round.min_stake, round.max_stake)?;
                let rate = orders::rate_ten_thousandths(&round.payout_rate)
                    .ok_or_else(|| AppError::internal("the round has an invalid payout rate"))?;
                let potential = orders::potential_payout(input.stake, rate)
                    .ok_or_else(errors::exposure_limit)?;
                // The totals of the order's book only: paper never offsets nor fills the real
                // book's exposure (BIN-15, PAP-7, EXC-5).
                orders::check_exposure(
                    round.up_potential,
                    round.down_potential,
                    input.side,
                    potential,
                    round.max_exposure,
                )?;
                let order = NewOrder {
                    id: ids::new(),
                    user_id: input.member_id,
                    round_id: round.id,
                    symbol_id: round.symbol_id,
                    book: input.book,
                    side: input.side,
                    stake: input.stake,
                    payout_rate: round.payout_rate.clone(),
                    idempotency_key: input.idempotency_key.clone(),
                    now,
                };
                if !orders.insert_order(tx, &order).await? {
                    // Another request with the same key committed first.
                    let row = orders
                        .find_order(tx.conn(), input.member_id, &input.idempotency_key)
                        .await?
                        .ok_or_else(|| AppError::internal("the order of the key vanished"))?;
                    return replay(row);
                }
                ledger
                    .post_stake(
                        tx,
                        &StakeEntry {
                            member_id: input.member_id,
                            asset_id: asset.id,
                            book: input.book,
                            amount: input.stake,
                            idempotency_key: format!("binary:stake:{}", order.id),
                            reference: order.id.to_string(),
                        },
                    )
                    .await?;
                orders.add_exposure(tx, &order, potential).await?;
                let seq = views.next_event_seq(tx, input.member_id).await?;
                Ok::<_, AppError>(PlacedBinaryOrder {
                    order: OrderRow {
                        id: order.id,
                        round_id: round.id,
                        symbol_code: round.symbol_code,
                        book: input.book,
                        side: input.side,
                        stake: input.stake,
                        payout_rate: round.payout_rate,
                        status: "open".to_owned(),
                        created_at: now,
                    },
                    replayed: false,
                    seq: Some(seq),
                })
            })
        })
        .await?;
        if let Some(seq) = placed.seq {
            // the round's totals changed with the stake (BIN-25)
            self.publish_round(placed.order.round_id).await;
            self.publish_order(placed.order.id, seq).await;
        }
        Ok(placed)
    }
}

// Tested on Postgres in `crates/app/tests/binary_flows.rs` (`place_binary_order_rules`) and over HTTP in
// `crates/app/tests/binary_http.rs`.
