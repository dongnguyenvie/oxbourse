use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use oxb_mod_ledger_port::{Book, EntryKind, Uuid, WalletType};
use serde::{Deserialize, Serialize};

use super::UseCases;
use crate::domain::sql;
use crate::infra::history::{self, HistoryFilter, HistoryRow};

/// One posting of a member's ledger history (LED-2) with the entry it belongs to.
pub type ListLedgerEntries = HistoryRow;

/// What narrows `listLedgerEntries`.
#[derive(Debug, Clone)]
pub struct ListLedgerEntriesFilter {
    pub book: Book,
    pub asset_id: Option<Uuid>,
    pub wallet_type: Option<WalletType>,
    pub kind: Option<EntryKind>,
}

/// The keyset of a history page (ENG-61).
#[derive(Serialize, Deserialize)]
struct HistoryCursor {
    at: DateTime<Utc>,
    id: Uuid,
}

impl UseCases {
    /// The member's postings, newest first (LED-2, LED-40: the account index is read per month
    /// partition).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_ledger_entries(
        &self,
        member_id: Uuid,
        filter: &ListLedgerEntriesFilter,
        input: &PageInput,
    ) -> Result<Page<ListLedgerEntries>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<HistoryCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let rows = history::history(
            self.db.conn(),
            member_id,
            &HistoryFilter {
                book: sql::book(filter.book),
                asset_id: filter.asset_id,
                wallet_type: filter.wallet_type.map(sql::wallet_type),
                kind: filter.kind.map(sql::kind),
            },
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        paging::build(rows, input, |r: &ListLedgerEntries| HistoryCursor {
            at: r.created_at,
            id: r.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listLedgerEntries rules (LED-2)"]
    fn list_ledger_entries_rules() {}
}
