use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{CopyWallet, UseCases};
use crate::infra::copy_wallets;

/// The result of `getMyCopyWallet`.
pub type GetMyCopyWallet = CopyWallet;

impl UseCases {
    /// The copier's wallet on a portfolio with its equity and PnL at the marks (CPY-76): the open
    /// one, else the newest closed.
    ///
    /// # Errors
    /// 404 when the member never followed the portfolio, a database error.
    pub async fn get_my_copy_wallet(
        &self,
        copier_id: Uuid,
        portfolio_id: Uuid,
    ) -> Result<GetMyCopyWallet, AppError> {
        let found = copy_wallets::wallet_of_portfolio(self.db.conn(), copier_id, portfolio_id)
            .await?
            .ok_or_else(|| AppError::not_found("no copy wallet on the portfolio"))?;
        let mut tx = self.db.begin().await?;
        let view = self
            .wallet_view(&mut tx, found.wallet, found.portfolio_nickname)
            .await?;
        tx.rollback().await?;
        Ok(view)
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_http.rs` (`copy_wallet_lifecycle`; equity and PnL also in `crates/app/tests/copytrading_flows.rs` (`profit_share_with_a_high_water_mark`), OXB-9.11).
