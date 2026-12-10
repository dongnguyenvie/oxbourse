//! What the copy wallet operations share: the copy wallet body, its enums and the parsing of
//! minor-unit strings (CPY-10..CPY-14).

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::schemas::invalid;
use crate::app::CopyWallet;
use crate::domain::copy_wallet::{CopyMode, WalletStatus};

// How mirrored orders are sized (CPY-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = CopyMode)]
pub enum CopyModeChoice {
    FixedAmount,
    FixedRatio,
}

impl From<CopyModeChoice> for CopyMode {
    fn from(m: CopyModeChoice) -> Self {
        match m {
            CopyModeChoice::FixedAmount => CopyMode::FixedAmount,
            CopyModeChoice::FixedRatio => CopyMode::FixedRatio,
        }
    }
}

impl From<CopyMode> for CopyModeChoice {
    fn from(m: CopyMode) -> Self {
        match m {
            CopyMode::FixedAmount => CopyModeChoice::FixedAmount,
            CopyMode::FixedRatio => CopyModeChoice::FixedRatio,
        }
    }
}

// The state of a copy wallet (CPY-10, CPY-13, CPY-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = CopyWalletStatus)]
pub enum CopyWalletStatusChoice {
    Active,
    Stopped,
    Unfollowing,
    Detached,
    Closed,
}

impl From<WalletStatus> for CopyWalletStatusChoice {
    fn from(s: WalletStatus) -> Self {
        match s {
            WalletStatus::Active => Self::Active,
            WalletStatus::Stopped => Self::Stopped,
            WalletStatus::Unfollowing => Self::Unfollowing,
            WalletStatus::Detached => Self::Detached,
            WalletStatus::Closed => Self::Closed,
        }
    }
}

// A copy wallet (CPY-10..CPY-13).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = CopyWalletView)]
pub struct CopyWalletBody {
    id: Uuid,
    portfolio_id: Uuid,
    portfolio_nickname: String,
    status: CopyWalletStatusChoice,
    /// Why copying stopped, when it did
    #[schema(nullable = true)]
    stop_reason: Option<String>,
    mode: CopyModeChoice,
    /// Minor units of USDT in `fixed_amount` mode
    #[schema(nullable = true)]
    fixed_margin: Option<String>,
    /// 0 follows the lead's leverage
    leverage: i32,
    /// 0 is off
    take_profit_bps: i32,
    /// 0 is off
    stop_loss_bps: i32,
    /// 0 is off
    max_loss_bps: i32,
    /// The amount put in, minor units of USDT
    invested: String,
    /// Funds in the wallet no position holds, minor units of USDT
    available: String,
    /// Held by open orders and positions, minor units of USDT
    margin: String,
    /// Unrealized PnL of the open positions at the marks, minor units of USDT (may be negative)
    unrealized_pnl: String,
    /// Free funds + position margin + unrealized PnL, minor units of USDT; 0 once closed
    equity: String,
    /// Realized PnL net of fees, funding and profit shares, minor units of USDT (may be negative); null once closed
    #[schema(nullable = true)]
    realized_pnl: Option<String>,
    /// Return on invested in basis points (may be negative); null once closed or with nothing invested
    #[schema(nullable = true)]
    roi_bps: Option<i64>,
    /// Profit shares paid to the lead, minor units of USDT
    profit_shares_paid: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    #[schema(nullable = true)]
    closed_at: Option<DateTime<Utc>>,
}

impl From<CopyWallet> for CopyWalletBody {
    fn from(w: CopyWallet) -> Self {
        Self {
            id: w.id,
            portfolio_id: w.portfolio_id,
            portfolio_nickname: w.portfolio_nickname,
            status: w.status.into(),
            stop_reason: w.stop_reason,
            mode: w.mode.into(),
            fixed_margin: w.fixed_margin.map(|m| m.to_string()),
            leverage: w.leverage,
            take_profit_bps: w.take_profit_bps,
            stop_loss_bps: w.stop_loss_bps,
            max_loss_bps: w.max_loss_bps,
            invested: w.invested.to_string(),
            available: w.available.to_string(),
            margin: w.margin.to_string(),
            unrealized_pnl: w.unrealized_pnl.to_string(),
            equity: w.equity.to_string(),
            realized_pnl: w.realized_pnl.map(|r| r.to_string()),
            roi_bps: w.roi_bps,
            profit_shares_paid: w.profit_shares_paid.to_string(),
            created_at: w.created_at,
            updated_at: w.updated_at,
            closed_at: w.closed_at,
        }
    }
}

// A single copy wallet answer (ENG-60, CPY-77): `{ wallet }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyWalletResponse {
    pub wallet: CopyWalletBody,
}

impl From<CopyWallet> for CopyWalletResponse {
    fn from(v: CopyWallet) -> Self {
        Self { wallet: v.into() }
    }
}

/// A minor-unit digit string as an `i64`; 422 on `location` when it is not one.
pub fn minor(location: &str, s: &str) -> Result<i64, AppError> {
    s.parse::<i64>()
        .ok()
        .filter(|n| *n >= 0)
        .ok_or_else(|| invalid(location, "expected an integer in a string, in minor units"))
}
