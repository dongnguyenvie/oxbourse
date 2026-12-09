//! `adminRunReconciliation` (LED-50, XAD-31): a staff member queues a reconciliation run now.

use oxb_kernel_core::AppError;
use oxb_mod_ledger_port::Uuid;

use super::{Meta, UseCases};
use crate::domain::reconcile::Run;

const ACTION_RUN: &str = "ledger.reconciliation.run";
const ENTITY_RUN: &str = "LedgerReconciliationRun";

impl UseCases {
    /// Records a `queued` run and queues the job (LED-50), then writes the audit row.
    ///
    /// # Errors
    /// A database or queue failure.
    pub async fn run_reconciliation_now(
        &self,
        staff_id: Uuid,
        meta: &Meta,
    ) -> Result<Run, AppError> {
        let run = self.request_reconciliation(staff_id).await?;
        let mut tx = self.db.begin().await?;
        self.record(
            &mut tx,
            &staff_id.to_string(),
            ACTION_RUN,
            ENTITY_RUN,
            &run.id.to_string(),
            None,
            Some(serde_json::json!({ "status": run.status.label() })),
            meta,
        )
        .await?;
        tx.commit().await?;
        Ok(run)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: unit: adminRunReconciliation records a queued staff run and its audit row"]
    fn run_reconciliation_now_rules() {}
}
