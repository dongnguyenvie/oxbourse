use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::UseCases;
use crate::infra::my_activity::{self, ShareAfter, ShareLine};

/// What `listMyCopyProfitShares` returns: one settlement of a copy wallet.
pub type ListMyCopyProfitShares = ShareLine;

/// The keyset of a shares page (ENG-61).
#[derive(Serialize, Deserialize)]
struct ShareCursor {
    at: chrono::DateTime<chrono::Utc>,
    id: Uuid,
}

impl UseCases {
    /// The profit shares the member paid as a copier, or earned as the lead (`as_lead`), newest
    /// first (CPY-31, CPY-41).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_my_copy_profit_shares(
        &self,
        member_id: Uuid,
        as_lead: bool,
        input: &PageInput,
    ) -> Result<Page<ListMyCopyProfitShares>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<ShareCursor>)
            .transpose()?
            .map(|c| ShareAfter {
                created_at: c.at,
                id: c.id,
            });
        let rows = my_activity::list_shares(
            self.db.conn(),
            member_id,
            as_lead,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        paging::build(rows, input, |s: &ShareLine| ShareCursor {
            at: s.created_at,
            id: s.id,
        })
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_flows.rs` (`profit_share_with_a_high_water_mark`, OXB-9.11).
