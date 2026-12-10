use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::WithdrawalStatus;
use uuid::Uuid;

use super::UseCases;
use super::withdrawal_send_job::MinedGas;
use crate::domain::{
    REASON_MAX, Withdrawal, can_move, withdrawal_not_found, withdrawal_not_pending,
};

impl UseCases {
    /// Fails an `approved`, `signing` or `broadcast` withdrawal (WAL-21): its hold is released
    /// (WAL-26, LED-11) in the same transaction. Failing a failed one returns it unchanged. The
    /// signing path (OXB-6.6) calls it when nothing was mined.
    pub async fn fail_withdrawal(&self, id: Uuid, reason: &str) -> Result<Withdrawal, AppError> {
        self.close_failed(id, reason, None).await
    }

    /// [`Self::fail_withdrawal`], posting the gas of a reverted transaction in the same database
    /// transaction (WAL-22).
    pub(crate) async fn close_failed(
        &self,
        id: Uuid,
        reason: &str,
        gas: Option<&MinedGas>,
    ) -> Result<Withdrawal, AppError> {
        let mut tx = self.db.begin().await?;
        let mut w = self
            .repo
            .lock_withdrawal(tx.conn(), id)
            .await?
            .ok_or_else(withdrawal_not_found)?;
        if w.status == WithdrawalStatus::Failed {
            tx.rollback().await?;
            return Ok(w);
        }
        if !can_move(w.status, WithdrawalStatus::Failed) {
            return Err(withdrawal_not_pending());
        }
        self.funds
            .release_hold(&mut tx, w.hold_id, &format!("withdrawal:{id}:release"))
            .await?;
        if let Some(gas) = gas {
            self.post_withdrawal_gas(&mut tx, id, gas).await?;
        }
        let now = self.clock.now();
        w.status = WithdrawalStatus::Failed;
        w.failure_reason = Some(reason.chars().take(REASON_MAX).collect());
        w.closed_at = Some(now);
        w.updated_at = now;
        self.repo.update_withdrawal(tx.conn(), &w).await?;
        tx.commit().await?;
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: failWithdrawal releases the hold from approved, signing and broadcast"]
    fn fail_withdrawal_rules() {}
}
