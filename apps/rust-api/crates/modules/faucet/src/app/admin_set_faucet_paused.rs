//! `adminSetFaucetPaused` (FCT-4, FCT-22): the staff pause switch, audited, no restart.

use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::AppError;
use serde_json::json;

use super::{AdminGetFaucetStats, UseCases, principal_uuid};
use crate::domain::Settings;

/// The client of a staff request, for the audit log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub ip: String,
    pub user_agent: String,
    pub request_id: String,
}

const AUDIT_PAUSE: &str = "faucet.pause";
const AUDIT_RESUME: &str = "faucet.resume";
const AUDIT_ENTITY: &str = "faucet_settings";

fn audit_state(s: &Settings) -> serde_json::Value {
    json!({ "paused": s.paused, "updatedBy": s.updated_by })
}

impl UseCases {
    /// Sets the pause switch (FCT-22); a change writes the audit row `faucet.pause` or
    /// `faucet.resume`, the current value again changes nothing. Returns the stats.
    pub async fn admin_set_faucet_paused(
        &self,
        admin_id: &str,
        paused: bool,
        meta: Meta,
    ) -> Result<AdminGetFaucetStats, AppError> {
        let staff = principal_uuid(admin_id)?;
        let mut tx = self.db.begin().await?;
        let before = self.repo.lock_settings(tx.conn()).await?;
        if before.paused == paused {
            tx.rollback().await?;
            return self.stats_with(before).await;
        }
        let after = Settings {
            paused,
            updated_by: Some(staff),
            updated_at: Some(self.clock.now()),
        };
        self.repo.write_settings(tx.conn(), &after).await?;
        self.audit
            .write(
                &mut tx,
                AuditEvent {
                    actor_id: Some(staff),
                    action: if paused { AUDIT_PAUSE } else { AUDIT_RESUME }.to_owned(),
                    entity_type: AUDIT_ENTITY.to_owned(),
                    entity_id: Some("1".to_owned()),
                    request_id: Some(meta.request_id).filter(|r| !r.is_empty()),
                    before_state: Some(audit_state(&before)),
                    after_state: Some(audit_state(&after)),
                    actor_ip: Some(meta.ip).filter(|v| !v.is_empty()),
                    user_agent: Some(meta.user_agent).filter(|v| !v.is_empty()),
                    ..AuditEvent::default()
                },
            )
            .await
            .map_err(AppError::internal)?;
        tx.commit().await?;
        self.stats_with(after).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: adminSetFaucetPaused audits a change, a repeat changes nothing"]
    fn admin_set_faucet_paused_rules() {}
}
