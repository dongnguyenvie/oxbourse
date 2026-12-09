use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_auth_port::{SIGNED_OUT, SignedOut};

use super::UseCases;

impl UseCases {
    /// Publishes `signedOut` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_signed_out(
        &self,
        tx: &mut Tx<'_>,
        event: &SignedOut,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, SIGNED_OUT, event)
            .await
            .map_err(AppError::internal)
    }
}
