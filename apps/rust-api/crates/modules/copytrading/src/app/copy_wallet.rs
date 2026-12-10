//! The copy wallet as the copier sees it (CPY-10..CPY-14), and the port its funds and positions
//! go through (ENG-583).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use uuid::Uuid;

use super::UseCases;
use crate::domain::copy_wallet::{CopyMode, WalletStatus, performance};
use crate::infra::copy_wallets::CopyWalletRow;

/// Where a copy wallet's funds and positions live, read and moved on the caller's transaction
/// (CPY-10, CPY-14). `oxb_app` implements it over the ledger: the funds sit on the system account
/// `copy:<walletId>` of the futures wallet, so a transfer is one balanced entry (LED-3).
#[async_trait]
pub trait CopyAccounts: Send + Sync {
    /// The USDT asset the copy wallets are held in.
    ///
    /// # Errors
    /// A database error.
    async fn settlement_asset(&self) -> Result<Uuid, AppError>;

    /// Moves `amount` minor units from the copier's available futures balance to the copy wallet,
    /// keyed `key` (LED-20).
    ///
    /// # Errors
    /// 422 `INSUFFICIENT_FUNDS`, a database error.
    async fn fund(
        &self,
        tx: &mut Tx<'_>,
        copier: Uuid,
        wallet: Uuid,
        asset: Uuid,
        amount: i64,
        key: &str,
    ) -> Result<(), AppError>;

    /// The funds of the copy wallet that no position holds, in minor units.
    ///
    /// # Errors
    /// A database error.
    async fn available(&self, tx: &mut Tx<'_>, wallet: Uuid, asset: Uuid)
    -> Result<i128, AppError>;

    /// What the wallet's futures account holds in open orders and positions (`locked`) and the
    /// unrealized PnL of its positions at the marks, minor units (CPY-76).
    ///
    /// # Errors
    /// A database error.
    async fn held(&self, wallet: Uuid, asset: Uuid) -> Result<(i128, i128), AppError>;

    /// The free funds (`available`) of the wallet's own futures account, in minor units.
    ///
    /// # Errors
    /// A database error.
    async fn free(&self, tx: &mut Tx<'_>, wallet: Uuid, asset: Uuid) -> Result<i128, AppError>;

    /// Moves `amount` minor units from the wallet's futures account to its funds account
    /// `copy:<walletId>`, keyed `key` (LED-20).
    ///
    /// # Errors
    /// 422 `INSUFFICIENT_FUNDS`, a database error.
    async fn sweep(
        &self,
        tx: &mut Tx<'_>,
        wallet: Uuid,
        asset: Uuid,
        amount: i128,
        key: &str,
    ) -> Result<(), AppError>;

    /// Moves `amount` minor units from the copy wallet's funds account to the futures wallet of
    /// member `copier` (the copier, or the lead for a profit share), keyed `key` (LED-20).
    ///
    /// # Errors
    /// A database error.
    async fn refund(
        &self,
        tx: &mut Tx<'_>,
        copier: Uuid,
        wallet: Uuid,
        asset: Uuid,
        amount: i64,
        key: &str,
    ) -> Result<(), AppError>;

    /// How many positions the copy wallet holds open.
    ///
    /// # Errors
    /// A database error.
    async fn open_positions(&self, tx: &mut Tx<'_>, wallet: Uuid) -> Result<i64, AppError>;

    /// Closes every position of the copy wallet at market (CPY-14); positions that cannot close
    /// at once stay open and show in `open_positions`.
    ///
    /// # Errors
    /// A database error.
    async fn close_positions(&self, tx: &mut Tx<'_>, wallet: Uuid) -> Result<(), AppError>;
}

/// A copy wallet (CPY-10..CPY-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyWallet {
    pub id: Uuid,
    pub portfolio_id: Uuid,
    pub portfolio_nickname: String,
    pub status: WalletStatus,
    pub stop_reason: Option<String>,
    pub mode: CopyMode,
    /// Minor units; present in `fixed_amount` mode.
    pub fixed_margin: Option<i64>,
    /// 0 follows the lead's.
    pub leverage: i32,
    pub take_profit_bps: i32,
    pub stop_loss_bps: i32,
    pub max_loss_bps: i32,
    /// The net amount put in, minor units.
    pub invested: i64,
    /// Funds in the wallet not held by a position, minor units.
    pub available: i128,
    /// Held by open orders and positions, minor units (CPY-76).
    pub margin: i128,
    /// Unrealized PnL of the open positions at the marks, minor units.
    pub unrealized_pnl: i128,
    /// `available + margin + unrealizedPnl`, 0 once closed.
    pub equity: i128,
    /// Realized PnL net of fees, funding and profit shares; none once closed.
    pub realized_pnl: Option<i128>,
    /// Return on `invested` in basis points; none once closed or with nothing invested.
    pub roi_bps: Option<i64>,
    /// The profit shares paid to the lead, minor units.
    pub profit_shares_paid: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
}

impl CopyWallet {
    /// The view of a row with the funds read for it and its portfolio's nickname.
    pub(crate) fn of(
        row: CopyWalletRow,
        nickname: String,
        available: i128,
        margin: i128,
        unrealized_pnl: i128,
        profit_shares_paid: i64,
    ) -> Self {
        let closed = row.status == WalletStatus::Closed.as_str();
        let perf = performance(available, margin, unrealized_pnl, row.invested, closed);
        Self {
            id: row.id,
            portfolio_id: row.portfolio_id,
            portfolio_nickname: nickname,
            status: WalletStatus::parse(&row.status).unwrap_or(WalletStatus::Active),
            stop_reason: row.stop_reason,
            mode: CopyMode::parse(&row.mode).unwrap_or(CopyMode::FixedRatio),
            fixed_margin: row.fixed_margin,
            leverage: row.leverage,
            take_profit_bps: row.take_profit_bps,
            stop_loss_bps: row.stop_loss_bps,
            max_loss_bps: row.max_loss_bps,
            invested: row.invested,
            available,
            margin: if closed { 0 } else { margin },
            unrealized_pnl: if closed { 0 } else { unrealized_pnl },
            equity: perf.equity,
            realized_pnl: perf.realized_pnl,
            roi_bps: perf.roi_bps,
            profit_shares_paid,
            created_at: row.created_at,
            updated_at: row.updated_at,
            closed_at: row.closed_at,
        }
    }
}

impl UseCases {
    /// Pays `amount` out of a copy wallet to `to`'s futures wallet, keyed `key` (CPY-14, CPY-15):
    /// the free funds of the wallet's futures account join its funds account first (keyed
    /// `copy-sweep:<walletId>:<key>:<amount>`), so the payout of `available` never takes the funds
    /// account below zero.
    pub(crate) async fn pay_out(
        &self,
        tx: &mut Tx<'_>,
        to: Uuid,
        wallet: Uuid,
        asset: Uuid,
        amount: i64,
        key: &str,
    ) -> Result<(), AppError> {
        let free = self.accounts.free(tx, wallet, asset).await?;
        if free > 0 {
            self.accounts
                .sweep(
                    tx,
                    wallet,
                    asset,
                    free,
                    &format!("copy-sweep:{wallet}:{key}:{free}"),
                )
                .await?;
        }
        self.accounts
            .refund(tx, to, wallet, asset, amount, key)
            .await
    }

    /// The view of a wallet row: its funds, what its positions hold and earn at the marks, and the
    /// profit shares paid (CPY-76). A closed wallet holds nothing.
    pub(crate) async fn wallet_view(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        row: CopyWalletRow,
        nickname: String,
    ) -> Result<CopyWallet, AppError> {
        let shares = crate::infra::profit_shares::paid_of_wallet(tx.conn(), row.id).await?;
        if row.status == WalletStatus::Closed.as_str() {
            return Ok(CopyWallet::of(row, nickname, 0, 0, 0, shares));
        }
        // One lock order: `held` runs on its own connection and creates the wallet's futures
        // account (committed) first; `available` then finds it on the caller's transaction. The
        // reverse order leaves the account uncommitted on `tx` while `held` waits on it.
        let (margin, unrealized) = self.accounts.held(row.id, row.asset_id).await?;
        let available = self.accounts.available(tx, row.id, row.asset_id).await?;
        Ok(CopyWallet::of(
            row, nickname, available, margin, unrealized, shares,
        ))
    }
}
