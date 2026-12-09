use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_ledger_port::{RECONCILIATION_DRIFTED, ReconciliationDrifted};

use super::UseCases;

impl UseCases {
    /// Publishes `reconciliationDrifted` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_reconciliation_drifted(
        &self,
        tx: &mut Tx<'_>,
        event: &ReconciliationDrifted,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, RECONCILIATION_DRIFTED, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: integration: publish_reconciliation_drifted writes one outbox row that rolls back with the transaction"]
    fn publish_reconciliation_drifted_outbox() {}
}
