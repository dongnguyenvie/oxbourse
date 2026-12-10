use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use uuid::Uuid;

use super::{CopyWallet, UseCases, member_lock};
use crate::domain::copy_wallet::WalletStatus;
use crate::domain::profit_share;
use crate::infra::copy_wallets::{self, CopyWalletRow};
use crate::infra::mirrors;

/// The result of `unfollowLeadTrader`.
pub type UnfollowLeadTrader = CopyWallet;

/// What `unfollowLeadTrader` takes (CPY-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnfollowLeadTraderInput {
    pub copier_id: Uuid,
    pub portfolio_id: Uuid,
    /// True: every copy position closes at market. False: they stay open as the copier's own.
    pub close_positions: bool,
}

impl UseCases {
    /// Stops copying a portfolio (CPY-14). Mirroring stops at once; with `close_positions` every
    /// position of the copy wallet closes at market. Once the wallet holds no position its funds
    /// return to the copier's futures wallet in one ledger entry and the wallet is `closed`;
    /// until then it is `unfollowing` (closing, or waiting for a copy in flight) or `detached`
    /// (positions kept as the copier's own). A `detached` wallet stays `detached` (CPY-33).
    ///
    /// # Errors
    /// 404 when the copier has no open copy wallet on the portfolio, a database error.
    pub async fn unfollow_lead_trader(
        &self,
        input: UnfollowLeadTraderInput,
    ) -> Result<UnfollowLeadTrader, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        tx.advisory_lock(member_lock(input.copier_id)).await?;
        let Some(wallet) =
            copy_wallets::open_wallet_for_update(tx.conn(), input.copier_id, input.portfolio_id)
                .await?
        else {
            tx.rollback().await?;
            return Err(AppError::not_found("no copy wallet on this portfolio"));
        };
        if input.close_positions {
            self.accounts.close_positions(&mut tx, wallet.id).await?;
        }
        let open = self.accounts.open_positions(&mut tx, wallet.id).await?;
        // A copy in flight holds margin its orders still need: no refund or share sweeps it back
        // until it lands; the wallet waits as it would for a position (CPY-27, CPY-28).
        let in_flight = mirrors::copy_in_flight(tx.conn(), wallet.id).await?;
        let row = if open == 0 && !in_flight {
            self.close_wallet(&mut tx, &wallet, input.close_positions, now)
                .await?
        } else {
            let status = if wallet.status == WalletStatus::Detached.as_str() {
                // A detached wallet stays detached, also when its positions are now closed: its
                // last share was taken and its close takes none (CPY-33).
                WalletStatus::Detached
            } else if input.close_positions || in_flight {
                // Closing; or a copy in flight: the housekeeping unfollows again once it lands
                // (CPY-18, CPY-28).
                WalletStatus::Unfollowing
            } else {
                // The positions become the copier's own: the last profit share is taken now
                // (CPY-33).
                self.settle_profit_share(
                    &mut tx,
                    wallet.id,
                    &profit_share::detach_period(wallet.id),
                    now,
                )
                .await?;
                WalletStatus::Detached
            };
            copy_wallets::set_status(
                tx.conn(),
                wallet.id,
                status.as_str(),
                Some(input.close_positions),
                now,
            )
            .await?
        };
        let nickname = copy_wallets::portfolio_nickname(tx.conn(), row.portfolio_id).await?;
        let view = self.wallet_view(&mut tx, row, nickname).await?;
        tx.commit().await?;
        Ok(view)
    }

    /// Returns what the wallet holds to the copier and closes it. The profit share due to the
    /// lead trader is settled first (CPY-31, CPY-33), unless the wallet is `detached`: its share
    /// was taken at the unfollow and what it made since is the copier's own.
    async fn close_wallet(
        &self,
        tx: &mut Tx<'_>,
        wallet: &CopyWalletRow,
        close_positions: bool,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<CopyWalletRow, AppError> {
        if wallet.status != WalletStatus::Detached.as_str() {
            self.settle_profit_share(tx, wallet.id, &profit_share::close_period(wallet.id), now)
                .await?;
        }
        let funds = self
            .accounts
            .available(tx, wallet.id, wallet.asset_id)
            .await?;
        if let Ok(amount) = i64::try_from(funds)
            && amount > 0
        {
            self.accounts
                .refund(
                    tx,
                    wallet.copier_id,
                    wallet.id,
                    wallet.asset_id,
                    amount,
                    &format!("copy-refund:{}", wallet.id),
                )
                .await?;
        }
        Ok(copy_wallets::set_status(
            tx.conn(),
            wallet.id,
            WalletStatus::Closed.as_str(),
            Some(close_positions),
            now,
        )
        .await?)
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_http.rs` (`copy_wallet_lifecycle`; the profit share at close and detach in `crates/app/tests/copytrading_flows.rs`, OXB-9.11).
