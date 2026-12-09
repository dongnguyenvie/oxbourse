//! The lead's desk on a lead portfolio (CPY-70..CPY-75): the portfolio's futures account, keyed by
//! the portfolio id (CPY-2, CPY-26), funded from the lead's futures wallet and traded through the
//! normal futures order path. The futures side is the [`LeadDesk`] trait the module declares
//! (ENG-583); `oxb_app` implements it over the futures module and the ledger. The helpers here
//! find the caller's portfolio and check what a suspended one may still do.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::paging::{Page, PageInput};
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::Tx;
use rust_decimal::Decimal;
use uuid::Uuid;

use super::UseCases;
use crate::domain::mirror::Side;
use crate::infra::{self, PortfolioRow};

/// The futures balance of a portfolio's account, minor units of the settle asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeskBalance {
    /// Free collateral (the ledger `available`).
    pub available: i128,
    /// Held by open orders and positions (the ledger `locked`).
    pub locked: i128,
    /// Unrealized PnL of the open positions at the marks.
    pub unrealized: i128,
}

/// An order of the lead on the portfolio's account, as `placeFuturesOrder` takes it (FUT-3..5,
/// FUT-8, FUT-18). Types and choices are the futures wire strings in snake case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskOrderRequest {
    pub symbol: String,
    pub side: Side,
    /// `limit`, `market`, `stop_market`, `stop_limit`, `take_profit` or `stop_loss`.
    pub order_type: String,
    /// `gtc`, `ioc`, `fok` or `post_only`.
    pub time_in_force: Option<String>,
    pub price: Option<Decimal>,
    pub quantity: Option<Decimal>,
    pub stop_price: Option<Decimal>,
    /// `mark` or `last`.
    pub working_type: Option<String>,
    pub close_position: bool,
    pub take_profit_price: Option<Decimal>,
    pub stop_loss_price: Option<Decimal>,
    pub reduce_only: bool,
    pub client_order_id: Option<String>,
}

/// An order of the portfolio's account and its state (SPT-12). Decimals are normalized strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskOrder {
    pub id: i64,
    pub symbol: String,
    pub client_order_id: Option<String>,
    pub side: String,
    pub order_type: String,
    pub time_in_force: Option<String>,
    pub price: Option<String>,
    pub quantity: String,
    pub reduce_only: bool,
    pub leverage: u32,
    pub executed_quantity: String,
    pub cumulative_quote_quantity: String,
    /// `untriggered`, `pending`, `new`, `partially_filled`, `filled`, `canceled`, `expired` or
    /// `rejected`.
    pub status: String,
    pub reject_reason: Option<String>,
    pub stop_price: Option<String>,
    pub working_type: Option<String>,
    pub close_position: bool,
    pub parent_order_id: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// What the order path answered: the order, and whether the engine answered in time (else 202,
/// XAP-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskPlaced {
    pub order: DeskOrder,
    pub answered: bool,
}

/// What a cancel of every open order answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskCanceled {
    pub canceled_order_ids: Vec<i64>,
    pub answered: bool,
}

/// A position of the portfolio's account at the mark (FUT-14). Decimals are normalized strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskPosition {
    pub symbol: String,
    /// `long`, `short` or `flat`.
    pub direction: String,
    pub quantity: String,
    pub entry_price: Option<String>,
    pub mark_price: Option<String>,
    pub notional: Option<String>,
    pub unrealized_pnl: Option<String>,
    pub margin: String,
    pub leverage: u32,
    pub maintenance_margin: Option<String>,
    pub margin_ratio: Option<String>,
    pub liquidation_price: Option<String>,
    pub realized_pnl: String,
    pub updated_at: DateTime<Utc>,
}

/// The futures module and the ledger as the lead's desk (ENG-583). `account` is the portfolio's
/// futures account: the portfolio id.
#[async_trait]
pub trait LeadDesk: Send + Sync {
    /// The settle asset of the portfolios (USDT) and the decimals of its minor unit.
    ///
    /// # Errors
    /// No USDT asset, a database error.
    async fn settlement(&self) -> Result<(Uuid, u32), AppError>;

    /// The account's futures balance in `asset`.
    ///
    /// # Errors
    /// A database error.
    async fn balance(&self, account: Uuid, asset: Uuid) -> Result<DeskBalance, AppError>;

    /// One `transfer` entry of `amount` between the lead's futures `available` and the account's,
    /// `into` the account or out of it, keyed `key` (LED-20). A short `available` is 422
    /// `INSUFFICIENT_FUNDS` (LED-6).
    ///
    /// # Errors
    /// `INSUFFICIENT_FUNDS`, `IDEMPOTENCY_CONFLICT`, a database error.
    #[allow(clippy::too_many_arguments)]
    async fn transfer(
        &self,
        tx: &mut Tx<'_>,
        member: Uuid,
        account: Uuid,
        asset: Uuid,
        amount: i64,
        into: bool,
        key: &str,
    ) -> Result<(), AppError>;

    /// Places an order on the account through `placeFuturesOrder` (its filters and risk checks).
    ///
    /// # Errors
    /// The codes of `placeFuturesOrder`.
    async fn place(
        &self,
        account: Uuid,
        request: DeskOrderRequest,
        key: &str,
    ) -> Result<DeskPlaced, AppError>;

    /// Cancels an open order of the account (`cancelFuturesOrder`).
    ///
    /// # Errors
    /// `ORDER_NOT_OPEN`, the codes of `cancelFuturesOrder`.
    async fn cancel(&self, account: Uuid, order_id: i64) -> Result<DeskPlaced, AppError>;

    /// Cancels the account's open orders, on one symbol or all (`cancelAllFuturesOrders`).
    ///
    /// # Errors
    /// The codes of `cancelAllFuturesOrders`.
    async fn cancel_all(
        &self,
        account: Uuid,
        symbol: Option<String>,
    ) -> Result<DeskCanceled, AppError>;

    /// Sets the account's leverage on a symbol (`setFuturesLeverage`, RSK-10).
    ///
    /// # Errors
    /// The codes of `setFuturesLeverage`.
    async fn set_leverage(
        &self,
        account: Uuid,
        symbol: &str,
        leverage: u32,
        key: &str,
    ) -> Result<DeskPosition, AppError>;

    /// The account's positions, on one symbol or all.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database error.
    async fn positions(
        &self,
        account: Uuid,
        symbol: Option<&str>,
    ) -> Result<Vec<DeskPosition>, AppError>;

    /// The account's open orders, newest first.
    ///
    /// # Errors
    /// `INVALID_CURSOR`, `UNKNOWN_SYMBOL`, a database error.
    async fn open_orders(
        &self,
        account: Uuid,
        symbol: Option<&str>,
        page: &PageInput,
    ) -> Result<Page<DeskOrder>, AppError>;

    /// The account's orders, open and ended, newest first.
    ///
    /// # Errors
    /// `INVALID_CURSOR`, `UNKNOWN_SYMBOL`, a database error.
    async fn order_history(
        &self,
        account: Uuid,
        symbol: Option<&str>,
        page: &PageInput,
    ) -> Result<Page<DeskOrder>, AppError>;
}

impl UseCases {
    /// The caller's lead portfolio (CPY-70); 404 when the member is not a lead trader.
    pub(crate) async fn my_portfolio(&self, member_id: Uuid) -> Result<PortfolioRow, AppError> {
        infra::portfolio_of(self.db.conn(), member_id)
            .await?
            .ok_or_else(|| AppError::not_found("no lead portfolio"))
    }

    /// A suspended portfolio only reduces (CPY-75): an order that may open or add to a position is
    /// 409 `COPY_PORTFOLIO_SUSPENDED`.
    pub(crate) fn ensure_may_open(portfolio: &PortfolioRow) -> Result<(), AppError> {
        if portfolio.status == "suspended" {
            return Err(AppError::conflict(
                codes::COPY_PORTFOLIO_SUSPENDED,
                "the lead portfolio is suspended: only reducing orders",
            ));
        }
        Ok(())
    }
}
