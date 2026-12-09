//! `adminRequestLedgerAdjustment` (XAD-31): the first half of a four-eyes adjustment.

use oxb_kernel_core::{AppError, FieldError, ids};
use oxb_kernel_db::{ConstraintKind, DbError};
use oxb_mod_ledger_port::{Amount, Book, Side, Uuid, WalletType};

use super::{Meta, UseCases};
use crate::domain::adjustment::{self, Adjustment, AdjustmentStatus};
use crate::infra::adjustments as store;

/// Audit action and entity of a requested adjustment.
pub(super) const ACTION_REQUEST: &str = "ledger.adjustment.request";
pub(super) const ENTITY: &str = "LedgerAdjustment";

/// What `adminRequestLedgerAdjustment` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestAdjustmentInput {
    pub member_id: Uuid,
    pub asset_id: Uuid,
    pub book: Book,
    pub wallet_type: WalletType,
    /// `Credit` raises the member's available balance, `Debit` lowers it.
    pub side: Side,
    pub amount: Amount,
    pub reason: String,
}

fn field(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// The audit snapshot of an adjustment.
pub(super) fn snapshot(a: &Adjustment) -> serde_json::Value {
    serde_json::json!({
        "memberId": a.member_id,
        "assetId": a.asset_id,
        "book": crate::domain::sql::book(a.book),
        "walletType": crate::domain::sql::wallet_type(a.wallet_type),
        "side": crate::domain::sql::side(a.side),
        "amount": a.amount.to_string(),
        "reason": a.reason,
        "status": a.status.label(),
        "entryId": a.entry_id,
    })
}

impl UseCases {
    /// Records a `pending` adjustment of one member wallet (XAD-31); nothing is posted until a
    /// second staff member approves it. Audit-logged.
    ///
    /// # Errors
    /// `VALIDATION_FAILED` (amount ≤ 0, reason empty or longer than 500, unknown asset), a
    /// database error.
    pub async fn request_ledger_adjustment(
        &self,
        staff_id: Uuid,
        input: RequestAdjustmentInput,
        meta: &Meta,
    ) -> Result<Adjustment, AppError> {
        if input.amount.minor() <= 0 {
            return Err(field("body.amount", "expected an amount > 0"));
        }
        let reason = adjustment::reason(&input.reason)
            .ok_or_else(|| field("body.reason", "expected 1 to 500 characters"))?;
        let a = Adjustment {
            id: ids::new(),
            member_id: input.member_id,
            asset_id: input.asset_id,
            book: input.book,
            wallet_type: input.wallet_type,
            side: input.side,
            amount: input.amount,
            reason,
            status: AdjustmentStatus::Pending,
            requested_by: staff_id,
            decided_by: None,
            decision_note: None,
            entry_id: None,
            created_at: self.clock.now(),
            decided_at: None,
        };
        let mut tx = self.db.begin().await?;
        if let Err(e) = store::insert(&mut tx, &a).await {
            let _ = tx.rollback().await;
            return Err(match e {
                DbError::Constraint {
                    kind: ConstraintKind::ForeignKey,
                    ..
                } => field("body.assetId", "unknown asset"),
                e => e.into(),
            });
        }
        self.record(
            &mut tx,
            &staff_id.to_string(),
            ACTION_REQUEST,
            ENTITY,
            &a.id.to_string(),
            None,
            Some(snapshot(&a)),
            meta,
        )
        .await?;
        tx.commit().await?;
        Ok(a)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: unit: adminRequestLedgerAdjustment rules (XAD-31)"]
    fn request_ledger_adjustment_rules() {}
}
