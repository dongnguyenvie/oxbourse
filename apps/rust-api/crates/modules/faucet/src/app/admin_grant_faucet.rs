//! `adminGrantFaucet` (FCT-20): staff top up a member from `system:faucet`, audited.

use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FaucetGrantSource;
use oxb_kernel_money::Amount;
use serde_json::json;
use uuid::Uuid;

use super::issue::{IssueRequest, Issued};
use super::{Meta, UseCases, principal_uuid};
use crate::domain::{Grant, faucet_disabled, member_not_found};

/// The audit action and entity of a staff grant.
const AUDIT_GRANT: &str = "faucet.grant";
const AUDIT_ENTITY: &str = "faucet_grant";

/// What `adminGrantFaucet` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminGrantFaucetInput {
    pub member_id: Uuid,
    /// The asset code (`USDT`).
    pub asset: String,
    /// Minor units of the asset, > 0.
    pub amount: Amount,
    /// The `Idempotency-Key` header, unique per staff member.
    pub idempotency_key: String,
}

impl UseCases {
    /// Grants faucet money to a member (FCT-20): the flag on (paused or not), a repeat of the
    /// staff member's key returns the first grant, the asset as FCT-3, the member exists, the
    /// per-request cap; one `faucet` entry, its grant row and the audit row `faucet.grant`.
    pub async fn admin_grant_faucet(
        &self,
        admin_id: &str,
        input: AdminGrantFaucetInput,
        meta: Meta,
    ) -> Result<Issued, AppError> {
        if !self.settings.enabled {
            return Err(faucet_disabled());
        }
        let staff = principal_uuid(admin_id)?;
        let code = input.asset.trim();
        if let Some(done) = self
            .replay(
                FaucetGrantSource::Staff,
                staff,
                &input.idempotency_key,
                input.member_id,
                code,
                input.amount,
            )
            .await?
        {
            return Ok(done);
        }
        let (asset, caps) = self.issuable(code).await?;
        if !self.members.exists(input.member_id).await? {
            return Err(member_not_found());
        }
        let audit = move |g: &Grant| AuditEvent {
            actor_id: Some(staff),
            action: AUDIT_GRANT.to_owned(),
            entity_type: AUDIT_ENTITY.to_owned(),
            entity_id: Some(g.id.to_string()),
            target_user_id: Some(g.user_id),
            request_id: Some(meta.request_id.clone()).filter(|r| !r.is_empty()),
            before_state: None,
            after_state: Some(json!({
                "memberId": g.user_id,
                "asset": g.asset_code,
                "amount": g.amount.to_string(),
                "entryId": g.entry_id,
            })),
            actor_ip: Some(meta.ip.clone()).filter(|v| !v.is_empty()),
            user_agent: Some(meta.user_agent.clone()).filter(|v| !v.is_empty()),
            ..AuditEvent::default()
        };
        self.issue(
            IssueRequest {
                member: input.member_id,
                asset,
                caps,
                amount: input.amount,
                source: FaucetGrantSource::Staff,
                granted_by: Some(staff),
                key: input.idempotency_key,
            },
            Some(&audit),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: adminGrantFaucet flag, replay per staff key, unknown member, per-request cap, audit row"]
    fn admin_grant_faucet_rules() {}
}
