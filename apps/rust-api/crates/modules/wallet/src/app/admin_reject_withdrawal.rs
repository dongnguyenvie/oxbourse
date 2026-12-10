use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::WithdrawalStatus;

use super::UseCases;
use super::admin_approve_withdrawal::{AUDIT_REJECT, Meta, audit_event, withdrawal_id};
use crate::domain::{
    REASON_MAX, Withdrawal, reason_required, withdrawal_not_found, withdrawal_not_pending,
};

impl UseCases {
    /// Rejects a `requested` withdrawal (WAL-21, XAD-30): its hold is released (WAL-26, LED-11),
    /// the reason is kept and the action audited.
    pub async fn admin_reject_withdrawal(
        &self,
        admin_id: &str,
        id: &str,
        reason: &str,
        meta: Meta,
    ) -> Result<Withdrawal, AppError> {
        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > REASON_MAX {
            return Err(reason_required());
        }
        let id = withdrawal_id(id)?;
        let mut tx = self.db.begin().await?;
        let before = self
            .repo
            .lock_withdrawal(tx.conn(), id)
            .await?
            .ok_or_else(withdrawal_not_found)?;
        if before.status != WithdrawalStatus::Requested {
            return Err(withdrawal_not_pending());
        }
        self.funds
            .release_hold(&mut tx, before.hold_id, &format!("withdrawal:{id}:release"))
            .await?;
        let now = self.clock.now();
        let mut w = before.clone();
        w.status = WithdrawalStatus::Rejected;
        w.rejected_by = Some(admin_id.to_owned());
        w.reject_reason = Some(reason.to_owned());
        w.closed_at = Some(now);
        w.updated_at = now;
        self.repo.update_withdrawal(tx.conn(), &w).await?;
        self.audit
            .write(
                &mut tx,
                audit_event(AUDIT_REJECT, admin_id, &before, &w, meta)?,
            )
            .await
            .map_err(AppError::internal)?;
        tx.commit().await?;
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: adminRejectWithdrawal releases the hold once, refuses a closed one"]
    fn admin_reject_withdrawal_rules() {}
}
