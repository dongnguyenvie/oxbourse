//! `adminRejectLedgerAdjustment` (XAD-31): a second staff member closes a request unposted.

use oxb_kernel_core::AppError;
use oxb_mod_ledger_port::Uuid;

use super::admin_request_ledger_adjustment::{ENTITY, snapshot};
use super::{Meta, UseCases};
use crate::domain::adjustment::{self, Adjustment, AdjustmentStatus};
use crate::infra::adjustments as store;

const ACTION_REJECT: &str = "ledger.adjustment.reject";

impl UseCases {
    /// Rejects a pending adjustment requested by another staff member (four-eyes); nothing is
    /// posted. Audit-logged with the note.
    ///
    /// # Errors
    /// `NOT_FOUND`, `ADJUSTMENT_DECIDED`, `FOUR_EYES_REQUIRED`, a database error.
    pub async fn reject_ledger_adjustment(
        &self,
        staff_id: Uuid,
        id: Uuid,
        note: Option<String>,
        meta: &Meta,
    ) -> Result<Adjustment, AppError> {
        let mut tx = self.db.begin().await?;
        let result = async {
            let before = store::lock(&mut tx, id)
                .await?
                .ok_or_else(|| AppError::not_found(""))?;
            before.decidable_by(staff_id)?;
            let after = Adjustment {
                status: AdjustmentStatus::Rejected,
                decided_by: Some(staff_id),
                decision_note: note.and_then(|n| adjustment::reason(&n)),
                decided_at: Some(self.clock.now()),
                ..before.clone()
            };
            store::decide(&mut tx, &after).await?;
            self.record(
                &mut tx,
                &staff_id.to_string(),
                ACTION_REJECT,
                ENTITY,
                &id.to_string(),
                Some(snapshot(&before)),
                Some(snapshot(&after)),
                meta,
            )
            .await?;
            Ok::<_, AppError>(after)
        }
        .await;
        match result {
            Ok(a) => {
                tx.commit().await?;
                Ok(a)
            }
            Err(e) => {
                let _ = tx.rollback().await;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: unit: adminRejectLedgerAdjustment closes a pending request without an entry"]
    fn reject_ledger_adjustment_rules() {}
}
