use oxb_infra_queue::JobError;

use super::UseCases;

impl UseCases {
    /// Listener of `assets.changed` (WAL-4): drops the cached registry. Idempotent, as delivery is
    /// at least once (ENG-589).
    pub async fn on_changed(&self) -> Result<(), JobError> {
        self.invalidate_registry().await;
        Ok(())
    }
}
