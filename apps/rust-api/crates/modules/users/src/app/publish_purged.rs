use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_users_port::{PURGED, Purged};

use super::UseCases;

impl UseCases {
    /// Publishes `purged` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_purged(&self, tx: &mut Tx<'_>, event: &Purged) -> Result<(), AppError> {
        self.events
            .publish_json(tx, PURGED, event)
            .await
            .map_err(AppError::internal)
    }
}
