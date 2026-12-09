//! The listeners of the module. Deletes are idempotent, so a redelivery is harmless.

use oxb_infra_queue::JobResult;

use super::{UseCases, retry};

impl UseCases {
    /// `auth.signedOut`: drops the tokens of that device (all of them when no device is named).
    pub async fn on_signed_out(&self, user_id: &str, device_id: &str) -> JobResult {
        let device = (!device_id.is_empty()).then_some(device_id);
        self.repo
            .delete_tokens(self.db.conn(), user_id, device)
            .await
            .map_err(retry)
    }

    /// `auth.signedOutEverywhere`, `users.deleted`: drops every token of the member.
    pub async fn on_user_gone(&self, user_id: &str) -> JobResult {
        self.repo
            .delete_tokens(self.db.conn(), user_id, None)
            .await
            .map_err(retry)
    }

    /// `users.purged`: drops the tokens, the toggles and the marketing rows (MKT-6).
    pub async fn on_user_purged(&self, user_id: &str) -> JobResult {
        self.on_user_gone(user_id).await?;
        self.consents
            .delete_user_marketing(self.db.conn(), user_id)
            .await
            .map_err(retry)?;
        self.repo
            .delete_preferences(self.db.conn(), user_id)
            .await
            .map_err(retry)
    }
}
