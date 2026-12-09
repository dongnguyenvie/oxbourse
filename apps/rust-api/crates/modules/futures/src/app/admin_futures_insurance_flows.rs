//! `adminFuturesInsuranceFlows` (XAD-32): the ledger entries that moved the insurance fund,
//! newest first.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{FundFlow, UseCases};

/// One fund movement.
pub type AdminFuturesInsuranceFlows = FundFlow;

/// The keyset of a flows page (ENG-61).
#[derive(Serialize, Deserialize)]
pub(super) struct FlowCursor {
    pub(super) at: DateTime<Utc>,
    pub(super) id: Uuid,
}

impl UseCases {
    /// The entries touching the insurance fund (liquidation fees and covers, funding residuals,
    /// adjustments), newest first (RSK-21, RSK-26, RSK-31).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn admin_futures_insurance_flows(
        &self,
        input: &PageInput,
    ) -> Result<Page<AdminFuturesInsuranceFlows>, AppError> {
        self.flows(false, input).await
    }

    pub(super) async fn flows(
        &self,
        liquidations: bool,
        input: &PageInput,
    ) -> Result<Page<FundFlow>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<FlowCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let asset = self.fund_asset().await?;
        let rows = self
            .book
            .fund_entries(
                &asset,
                liquidations,
                after,
                i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
            )
            .await?;
        paging::build(rows, input, |r: &FundFlow| FlowCursor {
            at: r.created_at,
            id: r.entry_id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminFuturesInsuranceFlows rules (XAD-32)"]
    fn admin_futures_insurance_flows_rules() {}
}
