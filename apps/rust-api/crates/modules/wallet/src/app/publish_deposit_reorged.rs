use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_wallet_port::{DEPOSIT_REORGED, DepositReorged};

use super::UseCases;

impl UseCases {
    /// Publishes `depositReorged` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_deposit_reorged(
        &self,
        tx: &mut Tx<'_>,
        event: &DepositReorged,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, DEPOSIT_REORGED, event)
            .await
            .map_err(AppError::internal)
    }
}

// Tested in `crates/app/tests/wallet_ops_flows.rs` (OXB-15.37, ENG-442, ENG-444).
