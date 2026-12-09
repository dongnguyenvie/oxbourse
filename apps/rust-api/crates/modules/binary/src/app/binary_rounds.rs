//! `binaryRounds` (BIN-16): the rounds of the binary symbols, newest first, paged (ENG-61).

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{RoundQuery, RoundView, UseCases};

/// What narrows `binaryRounds`.
pub type BinaryRoundsFilter = RoundQuery;

/// The keyset of a rounds page.
#[derive(Serialize, Deserialize)]
struct RoundCursor {
    at: DateTime<Utc>,
    id: Uuid,
}

impl UseCases {
    /// The rounds matching `filter`, newest `opens_at` first: the next `scheduled` round, the
    /// `open` one, then the history with its prices (BIN-16).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn binary_rounds(
        &self,
        filter: &BinaryRoundsFilter,
        input: &PageInput,
    ) -> Result<Page<RoundView>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<RoundCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let rows = self
            .views
            .rounds(
                self.db.conn(),
                filter,
                after,
                i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
            )
            .await?;
        paging::build(rows, input, |r: &RoundView| RoundCursor {
            at: r.opens_at,
            id: r.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: binaryRounds pages newest first with its filters"]
    fn binary_rounds_rules() {}
}
