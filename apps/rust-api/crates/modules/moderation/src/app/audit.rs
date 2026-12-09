//! The staff audit rows of the module, written in the caller's transaction.

use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::Tx;
use serde_json::Value;

use super::{Meta, UseCases};

pub const ENTITY_USER: &str = "User";
pub const ENTITY_BAN_ENTRY: &str = "BanEntry";

/// One audit row; the actor is the signed-in staff account (none for the system).
pub struct Entry<'a> {
    pub actor_id: Option<&'a str>,
    pub action: &'a str,
    pub entity: &'a str,
    pub entity_id: String,
    pub target_user_id: Option<&'a str>,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

impl UseCases {
    pub(super) async fn record(
        &self,
        tx: &mut Tx<'_>,
        meta: &Meta,
        e: Entry<'_>,
    ) -> Result<(), AppError> {
        let event = AuditEvent {
            id: Some(ids::new()),
            actor_id: e.actor_id.and_then(|a| a.parse().ok()),
            action: e.action.to_owned(),
            entity_type: e.entity.to_owned(),
            entity_id: Some(e.entity_id),
            target_user_id: e.target_user_id.and_then(|a| a.parse().ok()),
            request_id: meta.request_id.clone(),
            before_state: e.before,
            after_state: e.after,
            actor_ip: meta.ip.clone(),
            user_agent: meta.user_agent.clone(),
            created_at: Some(self.clock.now()),
        };
        self.audit.write(tx, event).await.map_err(|err| {
            tracing::error!(action = %e.action, error = %err, "moderation: audit write failed");
            AppError::internal(err)
        })
    }
}
