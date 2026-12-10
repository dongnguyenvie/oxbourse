use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{UseCases, member_uuid};
use crate::domain::Withdrawal;

/// The keyset of a withdrawals page: the id of the last row (UUID v7, time ordered).
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct IdCursor {
    pub id: Uuid,
}

impl UseCases {
    /// The member's withdrawals, newest first (XUI-6 history).
    pub async fn my_withdrawals(
        &self,
        user_id: &str,
        page: &PageInput,
    ) -> Result<Page<Withdrawal>, AppError> {
        let member = member_uuid(user_id)?;
        let before = page
            .after()
            .map(paging::decode::<IdCursor>)
            .transpose()?
            .map(|c| c.id);
        let limit = i64::try_from(page.fetch_limit()).unwrap_or(i64::MAX);
        let rows = self
            .repo
            .member_withdrawals(self.db.conn(), member, before, limit)
            .await?;
        paging::build(rows, page, |w| IdCursor { id: w.id })
    }
}

// Tested in `crates/app/tests/wallet_ops_flows.rs` (OXB-15.37, ENG-442, ENG-444).
