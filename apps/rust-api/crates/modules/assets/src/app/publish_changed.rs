use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_assets_port::{CHANGED, Changed};

use super::UseCases;

impl UseCases {
    /// Publishes `changed` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_changed(&self, tx: &mut Tx<'_>, event: &Changed) -> Result<(), AppError> {
        self.events
            .publish_json(tx, CHANGED, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: integration: publish_changed writes one outbox row that rolls back with the transaction"]
    fn publish_changed_outbox() {}
}
