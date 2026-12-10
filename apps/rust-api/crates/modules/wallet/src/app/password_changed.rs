//! The `auth.passwordChanged` listener (WAL-26, ACC-204): a member's password set, change or
//! removal flags their withdrawals `SECURITY_CHANGE` for 24 h, as a whitelist change does.

use oxb_infra_events::Delivery;
use oxb_infra_queue::{JobError, JobResult};
use oxb_mod_auth_port::PasswordChanged;
use uuid::Uuid;

use super::UseCases;

impl UseCases {
    /// Records the change at the event's time. Idempotent under at-least-once delivery: the
    /// stored time only moves forward. An event without a valid member id changes nothing.
    pub async fn record_password_change(&self, e: PasswordChanged, d: Delivery) -> JobResult {
        let Ok(member) = Uuid::parse_str(&e.user_id) else {
            tracing::warn!(member_id = %e.user_id, "wallet: passwordChanged without a member id");
            return Ok(());
        };
        self.repo
            .record_password_change(self.db.conn(), member, d.created_at)
            .await
            .map_err(|err| JobError::retry(err.to_string()))
    }
}
