use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{CopyWallet, UseCases};
use crate::infra::copy_wallets::{self, WalletAfter};

/// The keyset of a wallets page (ENG-61).
#[derive(Serialize, Deserialize)]
struct WalletCursor {
    at: chrono::DateTime<chrono::Utc>,
    id: Uuid,
}

impl UseCases {
    /// The copier's copy wallets, newest first, closed ones included as history (CPY-41).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_my_copy_wallets(
        &self,
        copier_id: Uuid,
        input: &PageInput,
    ) -> Result<Page<CopyWallet>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<WalletCursor>)
            .transpose()?
            .map(|c| WalletAfter {
                created_at: c.at,
                id: c.id,
            });
        let rows = copy_wallets::list_wallets(
            self.db.conn(),
            copier_id,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        let mut tx = self.db.begin().await?;
        let mut wallets = Vec::with_capacity(rows.len());
        for r in rows {
            wallets.push(
                self.wallet_view(&mut tx, r.wallet, r.portfolio_nickname)
                    .await?,
            );
        }
        tx.rollback().await?;
        paging::build(wallets, input, |w: &CopyWallet| WalletCursor {
            at: w.created_at,
            id: w.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listMyCopyWallets rules (CPY-41)"]
    fn list_my_copy_wallets_rules() {}
}
