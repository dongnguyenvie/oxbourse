use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::WithdrawalStatus;

use super::admin_approve_withdrawal::{Meta, audit_event, withdrawal_id};
use super::{SendOutcome, UseCases};
use crate::domain::{
    REASON_MAX, Withdrawal, reason_required, withdrawal_not_found, withdrawal_not_pending,
};

/// The audit action of a staff failure of a withdrawal (WAL-25).
pub(crate) const AUDIT_FAIL: &str = "wallet.withdrawal.fail";

impl UseCases {
    /// Fails a withdrawal by staff (WAL-21, WAL-25, XAD-30): an `approved` one at once; a
    /// `signing` or `broadcast` one only when nothing it signed can still be mined: its stored
    /// bytes are refused because the nonce is used and none of its transactions has a receipt.
    /// Its hold is released (WAL-26, LED-11) with no gas posted, the reason kept and the action
    /// audited; anything else → `WITHDRAWAL_NOT_PENDING`.
    pub async fn admin_fail_withdrawal(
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
        match before.status {
            WithdrawalStatus::Approved => {}
            WithdrawalStatus::Signing | WithdrawalStatus::Broadcast => {
                let s = self
                    .send_store
                    .signed(tx.conn(), id)
                    .await?
                    .ok_or_else(|| AppError::internal("signed withdrawal without a transaction"))?;
                if self.mined_receipt(&s).await?.is_some() {
                    return Err(withdrawal_not_pending());
                }
                // Only a nonce the chain gave another transaction proves the stored bytes (and
                // every replaced one, of the same nonce) can never be mined.
                match self.writer.send_raw(&s.signed_tx).await? {
                    SendOutcome::NonceTooLow(_) => {}
                    SendOutcome::Sent | SendOutcome::Refused(_) => {
                        return Err(withdrawal_not_pending());
                    }
                }
                if self.mined_receipt(&s).await?.is_some() {
                    return Err(withdrawal_not_pending());
                }
            }
            _ => return Err(withdrawal_not_pending()),
        }
        self.funds
            .release_hold(&mut tx, before.hold_id, &format!("withdrawal:{id}:release"))
            .await?;
        let now = self.clock.now();
        let mut w = before.clone();
        w.status = WithdrawalStatus::Failed;
        w.failure_reason = Some(reason.to_owned());
        w.closed_at = Some(now);
        w.updated_at = now;
        self.repo.update_withdrawal(tx.conn(), &w).await?;
        self.audit
            .write(
                &mut tx,
                audit_event(AUDIT_FAIL, admin_id, &before, &w, meta)?,
            )
            .await
            .map_err(AppError::internal)?;
        tx.commit().await?;
        Ok(w)
    }
}
