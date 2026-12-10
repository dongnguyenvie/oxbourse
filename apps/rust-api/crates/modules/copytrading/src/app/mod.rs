//! The use cases of the copytrading module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx. The member operations of OXB-9.1 are `apply_lead_trader`, `get_my_lead_application`,
//! `get_my_lead_portfolio` and `update_my_lead_portfolio` (CPY-1..3).

mod admin_approve_lead_application;
mod admin_lead_applications;
mod admin_lead_portfolios;
mod admin_reject_lead_application;
mod admin_restore_lead_portfolio;
mod admin_set_lead_portfolio_caps;
mod admin_set_lead_portfolio_hidden;
mod admin_suspend_lead_portfolio;
mod apply_lead_trader;
mod audit;
mod cancel_all_my_lead_portfolio_orders;
mod cancel_my_lead_portfolio_order;
mod close_my_lead_portfolio_position;
mod compute_stats_job;
mod copy_wallet;
mod follow_lead_trader;
mod get_lead_trader;
mod get_my_copy_wallet;
mod get_my_lead_application;
mod get_my_lead_portfolio;
mod get_my_lead_portfolio_balance;
mod lead_desk;
mod list_leaderboard;
mod list_my_copy_mirrors;
mod list_my_copy_profit_shares;
mod list_my_copy_wallets;
mod list_my_lead_portfolio_open_orders;
mod list_my_lead_portfolio_order_history;
mod list_my_lead_portfolio_positions;
mod list_my_lead_portfolio_transfers;
mod mirror;
mod moderate_portfolio;
mod place_my_lead_portfolio_order;
mod profit_share;
mod set_my_lead_portfolio_leverage;
mod settle_profit_shares_job;
mod transfer_my_lead_portfolio_funds;
mod unfollow_lead_trader;
mod update_my_copy_wallet;
mod update_my_lead_portfolio;

pub use admin_approve_lead_application::{
    AdminApproveLeadApplication, AdminApproveLeadApplicationInput,
};
pub use admin_lead_applications::{AdminLeadApplication, AdminLeadApplications};
pub use admin_lead_portfolios::{AdminLeadPortfolio, AdminLeadPortfolios};
pub use admin_reject_lead_application::{
    AdminRejectLeadApplication, AdminRejectLeadApplicationInput,
};
pub use admin_restore_lead_portfolio::{AdminRestoreLeadPortfolio, AdminRestoreLeadPortfolioInput};
pub use admin_set_lead_portfolio_caps::{
    AdminSetLeadPortfolioCaps, AdminSetLeadPortfolioCapsInput,
};
pub use admin_set_lead_portfolio_hidden::{
    AdminSetLeadPortfolioHidden, AdminSetLeadPortfolioHiddenInput,
};
pub use admin_suspend_lead_portfolio::{AdminSuspendLeadPortfolio, AdminSuspendLeadPortfolioInput};
pub use apply_lead_trader::{ApplyLeadTrader, ApplyLeadTraderInput};
pub use audit::{Audit, Meta};
pub use cancel_all_my_lead_portfolio_orders::CancelAllMyLeadPortfolioOrders;
pub use cancel_my_lead_portfolio_order::CancelMyLeadPortfolioOrder;
pub use close_my_lead_portfolio_position::{
    CloseMyLeadPortfolioPosition, CloseMyLeadPortfolioPositionInput,
};
pub use copy_wallet::{CopyAccounts, CopyWallet};
pub use follow_lead_trader::{FollowLeadTrader, FollowLeadTraderInput};
pub use get_lead_trader::{GetLeadTrader, StatsLine};
pub use get_my_copy_wallet::GetMyCopyWallet;
pub use get_my_lead_application::GetMyLeadApplication;
pub use get_my_lead_portfolio::GetMyLeadPortfolio;
pub use get_my_lead_portfolio_balance::GetMyLeadPortfolioBalance;
pub use lead_desk::{
    DeskBalance, DeskCanceled, DeskOrder, DeskOrderRequest, DeskPlaced, DeskPosition, LeadDesk,
};
pub use list_leaderboard::{LeaderboardEntry, ListLeaderboardInput};
pub use list_my_lead_portfolio_open_orders::ListMyLeadPortfolioOpenOrders;
pub use list_my_lead_portfolio_order_history::ListMyLeadPortfolioOrderHistory;
pub use list_my_lead_portfolio_positions::ListMyLeadPortfolioPositions;
pub use list_my_lead_portfolio_transfers::ListMyLeadPortfolioTransfers;
pub use mirror::{
    BATCH, CopyOrder, CopyPlaced, FillSource, Funding, MAX_BATCHES, MAX_FAN_OUTS, MirrorEngine,
    MirrorVenue, MoneyQuery, StreamCursor, Sweep, Tier, VenueFill, VenueMarket, WalletMoney,
    Worked,
};
pub use oxb_mod_admin_port::StaffAction;
pub use place_my_lead_portfolio_order::{
    PlaceMyLeadPortfolioOrder, PlaceMyLeadPortfolioOrderInput,
};
pub use set_my_lead_portfolio_leverage::{
    SetMyLeadPortfolioLeverage, SetMyLeadPortfolioLeverageInput,
};
pub use transfer_my_lead_portfolio_funds::{
    LeadTransfer, TransferMyLeadPortfolioFunds, TransferMyLeadPortfolioFundsInput,
};
pub use unfollow_lead_trader::{UnfollowLeadTrader, UnfollowLeadTraderInput};
pub use update_my_copy_wallet::{UpdateMyCopyWallet, UpdateMyCopyWalletInput};
pub use update_my_lead_portfolio::{UpdateMyLeadPortfolio, UpdateMyLeadPortfolioInput};

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::Db;
use oxb_kernel_http::Guards;
use uuid::Uuid;

use crate::domain::Visibility;
pub use crate::domain::stats::DayFacts;
use crate::infra::{ApplicationRow, PortfolioRow};
pub use list_my_copy_mirrors::ListMyCopyMirrors;
pub use list_my_copy_profit_shares::ListMyCopyProfitShares;

/// What the requirements of CPY-1 are checked against, read from the other modules by an adapter
/// in `oxb_app` (ENG-583).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeadFacts {
    /// When the member's account was created.
    pub account_created_at: DateTime<Utc>,
    /// Whole USDT in the member's futures wallet (available plus locked), rounded down.
    pub futures_balance_units: i64,
    /// Closed futures trades of the member (fills that realized profit or loss).
    pub closed_trades: i64,
}

/// The facts of an applicant (CPY-1).
#[async_trait]
pub trait LeadEligibility: Send + Sync {
    /// The facts of `member`.
    ///
    /// # Errors
    /// A database error.
    async fn facts(&self, member: Uuid) -> Result<LeadFacts, AppError>;
}

/// The copiers of a portfolio, summed (CPY-4); identities never leave the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CopierBook {
    /// Σ copier copy-wallet equity, minor units of USDT.
    pub aum: i64,
    /// Copiers with an active copy wallet.
    pub copiers: i32,
}

/// What the stats job reads from the futures and copy books (CPY-4, CPY-8), through an adapter in
/// `oxb_app` (ENG-583).
#[async_trait]
pub trait StatsSource: Send + Sync {
    /// The fills of a futures account (the portfolio id, CPY-73) per UTC day, oldest first, one entry per day with at least one fill.
    async fn daily_facts(&self, account: Uuid) -> Result<Vec<DayFacts>, AppError>;
    /// The equity of a futures account (the portfolio id) now (available plus locked), minor units of USDT.
    async fn equity(&self, account: Uuid) -> Result<i64, AppError>;
    /// Σ equity of `wallets` (`(wallet, asset)`): each one's funds account plus its own futures
    /// account, available and locked, minor units (CPY-4, CPY-10), in one read whatever their
    /// number (ENG-567).
    async fn wallets_equity(&self, wallets: &[(Uuid, Uuid)]) -> Result<i128, AppError>;
}

/// A lead application as the member sees it (CPY-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    pub id: Uuid,
    pub nickname: String,
    pub bio: String,
    pub avatar_file_id: Option<Uuid>,
    /// `pending`, `approved` or `rejected`.
    pub status: String,
    /// The staff reason of a decision, shown to the member (CPY-50).
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
}

impl From<ApplicationRow> for Application {
    fn from(r: ApplicationRow) -> Self {
        Self {
            id: r.id,
            nickname: r.nickname,
            bio: r.bio,
            avatar_file_id: r.avatar_file_id,
            status: r.status,
            reason: r.reason,
            created_at: r.created_at,
            decided_at: r.decided_at,
        }
    }
}

/// A lead portfolio with its profile and settings (CPY-2, CPY-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portfolio {
    pub id: Uuid,
    pub nickname: String,
    pub bio: String,
    pub avatar_file_id: Option<Uuid>,
    pub visibility: Visibility,
    /// Present exactly when private.
    pub invite_code: Option<String>,
    pub max_copiers: i32,
    /// The staff cap on `max_copiers`.
    pub staff_max_copiers: i32,
    /// Minor units of USDT.
    pub min_copy_amount: i64,
    pub profit_share_bps: i32,
    /// Empty: every symbol.
    pub allowed_symbols: Vec<String>,
    /// The slippage cap of mirrored orders, bps; `None` takes the config's (CPY-74).
    pub max_slippage_bps: Option<i32>,
    /// `active` or `suspended`.
    pub status: String,
    /// The reason of the last staff moderation (CPY-50); `None` when never moderated.
    pub moderation_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<PortfolioRow> for Portfolio {
    fn from(r: PortfolioRow) -> Self {
        Self {
            id: r.id,
            nickname: r.nickname,
            bio: r.bio,
            avatar_file_id: r.avatar_file_id,
            visibility: Visibility::parse(&r.visibility).unwrap_or(Visibility::Public),
            invite_code: r.invite_code,
            max_copiers: r.max_copiers,
            staff_max_copiers: r.staff_max_copiers,
            min_copy_amount: r.min_copy_amount,
            profit_share_bps: r.profit_share_bps,
            allowed_symbols: r.allowed_symbols,
            max_slippage_bps: r.max_slippage_bps,
            status: r.status,
            moderation_reason: None,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    eligibility: Arc<dyn LeadEligibility>,
    accounts: Arc<dyn CopyAccounts>,
    /// The lead's desk on the portfolio's futures account (CPY-70..CPY-75).
    desk: Arc<dyn LeadDesk>,
    stats: Arc<dyn StatsSource>,
    guards: Arc<Guards>,
    audit: Arc<dyn Audit>,
}

impl UseCases {
    /// Binds the use cases to their components.
    #[allow(
        clippy::too_many_arguments,
        reason = "a constructor takes each shared component and port by name"
    )]
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        eligibility: Arc<dyn LeadEligibility>,
        accounts: Arc<dyn CopyAccounts>,
        desk: Arc<dyn LeadDesk>,
        stats: Arc<dyn StatsSource>,
        guards: Arc<Guards>,
        audit: Arc<dyn Audit>,
    ) -> Self {
        Self {
            db,
            clock,
            eligibility,
            accounts,
            desk,
            stats,
            guards,
            audit,
        }
    }
}

impl oxb_kernel_http::GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}

/// The member's rows are serialised on this lock while an application or an update is written.
pub(crate) fn member_lock(member_id: Uuid) -> i64 {
    const SALT: i64 = 0x0C07_7A4D_E15B_93A1;
    let b = member_id.as_bytes();
    i64::from_be_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]) ^ SALT
}
