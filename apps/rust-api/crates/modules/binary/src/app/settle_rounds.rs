//! Settlement (BIN-12, BIN-13, BIN-14, BIN-23): pays the orders of `settling` rounds and refunds
//! the orders of `void` rounds, one transaction per order, then marks a `settling` round `settled`
//! once no order is `open`. Run by `binary.advance-rounds` after it moves the rounds, so a crash
//! mid-round leaves the rest `open` and the next run settles them.

use chrono::{DateTime, Utc};
use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_core::AppError;
use oxb_kernel_money::Amount;

use super::{OpenOrder, Payout, RoundToSettle, UseCases};
use crate::domain::settlement::{payout_key, quote_asset, round_result, settle_order};

/// Rounds one run looks at.
const ROUND_BATCH: i64 = 50;

/// Orders of one round one run settles; the rest wait for the next run.
const ORDER_BATCH: i64 = 1_000;

impl UseCases {
    /// Settles what is due at `now`. Idempotent: each order is locked while `open`, its entry is
    /// keyed `binary:<roundId>:<orderId>` (LED-20) and its status is guarded on `open`, so a run
    /// repeated or racing another pays an order once (BIN-13).
    ///
    /// # Errors
    /// A retry when a round or an order could not be settled; the others still are.
    pub(super) async fn settle_rounds(&self, now: DateTime<Utc>) -> JobResult {
        let rounds = self
            .settlement
            .rounds_to_settle(self.db.conn(), ROUND_BATCH)
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let mut failed = 0_usize;
        for round in rounds {
            if let Err(e) = self.settle_round(&round, now).await {
                failed += 1;
                tracing::error!(round = %round.id, error = %e, "binary: settlement failed, retried next run");
            }
        }
        if failed > 0 {
            return Err(JobError::retry(format!(
                "binary: {failed} round(s) not settled"
            )));
        }
        Ok(())
    }

    /// Settles up to [`ORDER_BATCH`] `open` orders of one round and finishes it when none is left.
    async fn settle_round(
        &self,
        round: &RoundToSettle,
        now: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let result = round_result(round.void, round.open_price, round.close_price);
        let orders = self
            .settlement
            .open_orders(self.db.conn(), round.id, ORDER_BATCH)
            .await?;
        if !orders.is_empty() {
            let code = quote_asset(&round.symbol_code).ok_or_else(|| {
                AppError::internal(format!(
                    "binary symbol {} has no quote asset",
                    round.symbol_code
                ))
            })?;
            let asset_id = self
                .ledger
                .asset_id(self.db.conn(), code)
                .await?
                .ok_or_else(|| {
                    AppError::internal(format!("asset {code} is not in the registry"))
                })?;
            let mut first_error = None;
            for order in &orders {
                if let Err(e) = self.settle_order(round, result, asset_id, order, now).await {
                    tracing::error!(round = %round.id, order = %order.id, error = %e, "binary: order not settled");
                    first_error.get_or_insert(e);
                }
            }
            if let Some(e) = first_error {
                return Err(e);
            }
        }
        if !round.void
            && self
                .settlement
                .finish_round(self.db.conn(), round.id, now)
                .await?
        {
            tracing::debug!(round = %round.id, ?result, "binary: round settled");
            self.publish_round(round.id).await;
        }
        Ok(())
    }

    /// One order in one transaction: lock it while `open`, post its entry (none for a loser) and
    /// record its result. A rollback or crash leaves it `open` for the next run.
    async fn settle_order(
        &self,
        round: &RoundToSettle,
        result: crate::domain::settlement::RoundResult,
        asset_id: uuid::Uuid,
        order: &OpenOrder,
        now: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let settled = settle_order(result, order.side, order.stake, order.payout_rate)
            .map_err(|e| AppError::internal(format!("binary payout of order {}: {e}", order.id)))?;
        let mut tx = self.db.begin().await?;
        if !self.settlement.lock_open_order(&mut tx, order.id).await? {
            // Settled by another run, or held by one right now.
            return Ok(());
        }
        if settled.payout > Amount::ZERO {
            self.ledger
                .post_payout(
                    &mut tx,
                    &Payout {
                        member_id: order.user_id,
                        book: order.book,
                        asset_id,
                        amount: settled.payout,
                        idempotency_key: payout_key(round.id, order.id),
                        reference: order.id.to_string(),
                    },
                )
                .await?;
        }
        if self
            .settlement
            .close_order(&mut tx, order.id, settled.status, settled.payout, now)
            .await?
        {
            let seq = self.views.next_event_seq(&mut tx, order.user_id).await?;
            tx.commit().await?;
            self.publish_order(order.id, seq).await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: settle_rounds pays each order once across a crash and a rerun (BIN-13)"]
    fn settle_rounds_resumes() {}

    #[test]
    #[ignore = "test ticket: property: pool + members sum unchanged by a round (BIN-17)"]
    fn settle_rounds_conserves() {}
}
