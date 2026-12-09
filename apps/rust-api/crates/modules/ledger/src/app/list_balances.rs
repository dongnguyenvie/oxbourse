use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use oxb_mod_ledger_port::{Book, Uuid, WalletType};
use serde::{Deserialize, Serialize};

use super::UseCases;
use crate::domain::sql;
use crate::infra::history::{self, BalanceAfter, BalanceFilter, BalanceGroup};

/// One balance of a member (LED-1, LED-5): the two sub-balances of an asset in a wallet, in minor
/// units.
pub type ListBalances = BalanceGroup;

/// What narrows `listBalances`.
#[derive(Debug, Clone)]
pub struct ListBalancesFilter {
    pub book: Book,
    pub wallet_type: Option<WalletType>,
    pub asset_id: Option<Uuid>,
}

/// The keyset of a balances page (ENG-61).
#[derive(Serialize, Deserialize)]
struct BalanceCursor {
    asset: Uuid,
    book: String,
    wallet: String,
}

impl UseCases {
    /// The member's balances (LED-5), O(1) per account from the cached rows, a page ordered by
    /// (asset, wallet type).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_balances(
        &self,
        member_id: Uuid,
        filter: &ListBalancesFilter,
        input: &PageInput,
    ) -> Result<Page<ListBalances>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<BalanceCursor>)
            .transpose()?
            .map(|c| BalanceAfter {
                asset_id: c.asset,
                book: c.book,
                wallet_type: c.wallet,
            });
        let rows = history::balance_groups(
            self.db.conn(),
            member_id,
            &BalanceFilter {
                book: sql::book(filter.book),
                wallet_type: filter.wallet_type.map(sql::wallet_type),
                asset_id: filter.asset_id,
            },
            after.as_ref(),
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        paging::build(rows, input, |r: &ListBalances| BalanceCursor {
            asset: r.asset_id,
            book: r.book.clone(),
            wallet: r.wallet_type.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listBalances rules (LED-5)"]
    fn list_balances_rules() {}
}
