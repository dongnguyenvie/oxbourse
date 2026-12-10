use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_auth_port::{SIGNED_OUT_EVERYWHERE, SignedOutEverywhere};

use super::UseCases;

impl UseCases {
    /// Publishes `signedOutEverywhere` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_signed_out_everywhere(
        &self,
        tx: &mut Tx<'_>,
        event: &SignedOutEverywhere,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, SIGNED_OUT_EVERYWHERE, event)
            .await
            .map_err(AppError::internal)
    }
}
