use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::UseCases;
use super::transfer_my_lead_portfolio_funds::LeadTransfer;
use crate::infra::lead_transfers::{self, TransferAfter};

/// What `listMyLeadPortfolioTransfers` returns.
pub type ListMyLeadPortfolioTransfers = LeadTransfer;

/// The keyset of a transfers page (ENG-61).
#[derive(Serialize, Deserialize)]
struct TransferCursor {
    at: chrono::DateTime<chrono::Utc>,
    id: Uuid,
}

impl UseCases {
    /// The lead's transfers into and out of the portfolio's account, newest first (CPY-70).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, `INVALID_CURSOR`, a database error.
    pub async fn list_my_lead_portfolio_transfers(
        &self,
        member_id: Uuid,
        input: &PageInput,
    ) -> Result<Page<ListMyLeadPortfolioTransfers>, AppError> {
        let portfolio = self.my_portfolio(member_id).await?;
        let after = input
            .after()
            .map(paging::decode::<TransferCursor>)
            .transpose()?
            .map(|c| TransferAfter {
                created_at: c.at,
                id: c.id,
            });
        let rows = lead_transfers::list(
            self.db.conn(),
            portfolio.id,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        let transfers: Vec<LeadTransfer> = rows.into_iter().map(Into::into).collect();
        paging::build(transfers, input, |t: &LeadTransfer| TransferCursor {
            at: t.created_at,
            id: t.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: listMyLeadPortfolioTransfers (CPY-70)"]
    fn list_my_lead_portfolio_transfers_rules() {}
}
