//! `adminLedgerAdjustments` and `adminLedgerAdjustment` (XAD-31): the four-eyes queue.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use oxb_mod_ledger_port::Uuid;
use serde::{Deserialize, Serialize};

use super::UseCases;
use crate::domain::adjustment::{Adjustment, AdjustmentStatus};
use crate::infra::adjustments as store;

/// What narrows the adjustments page.
#[derive(Debug, Clone, Default)]
pub struct AdjustmentsFilter {
    pub status: Option<AdjustmentStatus>,
    pub member_id: Option<Uuid>,
}

/// The keyset of an adjustments page (ENG-61).
#[derive(Serialize, Deserialize)]
struct AdjustmentCursor {
    at: DateTime<Utc>,
    id: Uuid,
}

impl UseCases {
    /// Adjustments newest first (ENG-61).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn ledger_adjustments(
        &self,
        filter: &AdjustmentsFilter,
        input: &PageInput,
    ) -> Result<Page<Adjustment>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<AdjustmentCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let limit = i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX);
        let rows = store::list(
            self.db.conn(),
            filter.status,
            filter.member_id,
            after,
            limit,
        )
        .await?;
        paging::build(rows, input, |a: &Adjustment| AdjustmentCursor {
            at: a.created_at,
            id: a.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: unit: adminLedgerAdjustments pages newest first and filters by status"]
    fn ledger_adjustments_rules() {}
}
