use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::WithdrawalStatus;
use serde_json::json;
use uuid::Uuid;

use super::UseCases;
use crate::domain::{
    Withdrawal, second_approver_required, status_label, withdrawal_not_found,
    withdrawal_not_pending,
};

/// The client of a staff request, for the audit log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub ip: String,
    pub user_agent: String,
    pub request_id: String,
}

/// The audit action of a first (four-eyes) approval, a final approval and a rejection.
pub(crate) const AUDIT_FIRST_APPROVAL: &str = "wallet.withdrawal.first_approval";
pub(crate) const AUDIT_APPROVE: &str = "wallet.withdrawal.approve";
pub(crate) const AUDIT_REJECT: &str = "wallet.withdrawal.reject";
pub(crate) const AUDIT_ENTITY: &str = "wallet_withdrawal";

/// A withdrawal id from a path; one that does not parse is not found.
pub(crate) fn withdrawal_id(id: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(id).map_err(|_| withdrawal_not_found())
}

/// The audited state of a withdrawal.
pub(crate) fn audit_state(w: &Withdrawal) -> serde_json::Value {
    json!({
        "status": status_label(w.status),
        "amount": w.amount.to_string(),
        "asset": w.asset_code,
        "firstApproverId": w.first_approver_id,
        "approvedBy": w.approved_by,
        "rejectedBy": w.rejected_by,
    })
}

/// An audit row of a staff action on a withdrawal.
///
/// # Errors
/// `INTERNAL` when `admin_id` is not a uuid.
pub(crate) fn audit_event(
    action: &str,
    admin_id: &str,
    before: &Withdrawal,
    after: &Withdrawal,
    meta: Meta,
) -> Result<AuditEvent, AppError> {
    // an audit row always names its actor (ENG-608)
    let actor = Uuid::parse_str(admin_id)
        .map_err(|e| AppError::internal(format!("staff id is not a uuid: {e}")))?;
    Ok(AuditEvent {
        actor_id: Some(actor),
        action: action.to_owned(),
        entity_type: AUDIT_ENTITY.to_owned(),
        entity_id: Some(after.id.to_string()),
        target_user_id: Some(after.user_id),
        request_id: Some(meta.request_id).filter(|r| !r.is_empty()),
        before_state: Some(audit_state(before)),
        after_state: Some(audit_state(after)),
        actor_ip: Some(meta.ip).filter(|v| !v.is_empty()),
        user_agent: Some(meta.user_agent).filter(|v| !v.is_empty()),
        ..AuditEvent::default()
    })
}

impl UseCases {
    /// Approves a `requested` withdrawal that waits for review (WAL-21, XAD-30). Above the
    /// asset's dual threshold the first approval is recorded and the withdrawal stays `requested`
    /// until a second, different staff member approves (four-eyes, `SECOND_APPROVER_REQUIRED`).
    /// Each step is audited.
    pub async fn admin_approve_withdrawal(
        &self,
        admin_id: &str,
        id: &str,
        meta: Meta,
    ) -> Result<Withdrawal, AppError> {
        let id = withdrawal_id(id)?;
        let mut tx = self.db.begin().await?;
        let before = self
            .repo
            .lock_withdrawal(tx.conn(), id)
            .await?
            .ok_or_else(withdrawal_not_found)?;
        if before.status != WithdrawalStatus::Requested || !before.review_required {
            return Err(withdrawal_not_pending());
        }
        let now = self.clock.now();
        let mut w = before.clone();
        let action = match &before.first_approver_id {
            None if before.dual_required => {
                w.first_approver_id = Some(admin_id.to_owned());
                w.first_approved_at = Some(now);
                AUDIT_FIRST_APPROVAL
            }
            Some(first) if first == admin_id => return Err(second_approver_required()),
            _ => {
                w.status = WithdrawalStatus::Approved;
                w.approved_by = Some(admin_id.to_owned());
                w.approved_at = Some(now);
                AUDIT_APPROVE
            }
        };
        w.updated_at = now;
        self.repo.update_withdrawal(tx.conn(), &w).await?;
        self.audit
            .write(&mut tx, audit_event(action, admin_id, &before, &w, meta)?)
            .await
            .map_err(AppError::internal)?;
        tx.commit().await?;
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: adminApproveWithdrawal single and four-eyes approval, same approver refused"]
    fn admin_approve_withdrawal_rules() {}
}
