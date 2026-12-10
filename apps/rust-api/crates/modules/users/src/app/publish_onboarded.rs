use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_users_port::{ONBOARDED, Onboarded};

use super::UseCases;

impl UseCases {
    /// Publishes `onboarded` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_onboarded(
        &self,
        tx: &mut Tx<'_>,
        event: &Onboarded,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, ONBOARDED, event)
            .await
            .map_err(AppError::internal)
    }
}
