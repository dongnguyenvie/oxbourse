//! The use cases of the futures module, one per file. [`UseCases`] holds what they share and each
//! use case is one method in its own file; the ports they need are declared here, so a use case
//! never sees sqlx, the ledger, the event log or the risk engine. The gateway (FUT-11, FUT-12,
//! XAP-5) is in `gateway`, the projection and settlement of the perp events (FUT-13) in
//! [`projector`], the private streams (XAP-20, XAP-21, FUT-17) in [`streams`].

pub mod accounts;
mod adjust_futures_margin;
mod adl;
mod admin_futures_funding_rates;
mod admin_futures_insurance_flows;
mod admin_futures_insurance_fund;
mod admin_futures_liquidations;
mod admin_futures_markets;
mod admin_futures_positions;
mod audit;
mod cancel_all_futures_orders;
mod cancel_futures_order;
mod cross_margin;
pub mod data;
pub mod funding_feed;
mod gateway;
mod get_futures_depth;
mod get_futures_margin_type;
mod get_futures_order;
mod get_futures_position_mode;
mod hedge;
mod list_futures_funding_rates;
mod list_futures_markets;
mod list_futures_my_trades;
mod list_futures_open_orders;
mod list_futures_order_history;
mod list_futures_positions;
pub mod mark_feed;
mod place_futures_order;
pub mod projector;
mod risk_engine;
mod risk_feeds;
mod risk_loop;
pub mod risk_service;
mod risk_service_adl;
mod risk_service_cross;
mod risk_service_hedge;
#[cfg(test)]
mod risk_service_tests;
mod set_futures_leverage;
mod set_futures_margin_type;
mod set_futures_position_mode;
pub mod streams;
mod sweep_pending_orders_job;
mod triggers;
mod view;

pub use adjust_futures_margin::{AdjustFuturesMargin, AdjustFuturesMarginInput, MarginChange};
pub use audit::Meta;
pub use cancel_all_futures_orders::{CancelAllFuturesOrders, CancelAllFuturesOrdersInput};
pub use cancel_futures_order::CancelFuturesOrder;
pub use cross_margin::CrossHolder;
pub use get_futures_order::GetFuturesOrder;
pub use list_futures_funding_rates::ListFuturesFundingRates;
pub use list_futures_markets::ListFuturesMarkets;
pub use list_futures_my_trades::ListFuturesMyTrades;
pub use list_futures_open_orders::ListFuturesOpenOrders;
pub use list_futures_order_history::ListFuturesOrderHistory;
pub use list_futures_positions::ListFuturesPositions;
pub use oxb_mod_admin_port::StaffAction;
pub use place_futures_order::{PlaceFuturesOrder, PlaceFuturesOrderInput};
pub use projector::Projector;
pub use risk_engine::EngineRisk;
pub use risk_feeds::LogFeeds;
pub use risk_loop::RiskMarket;
pub use risk_service::{RiskSettings, run_risk};
pub use set_futures_leverage::{SetFuturesLeverage, SetFuturesLeverageInput};
pub use sweep_pending_orders_job::Swept;
pub use view::{FuturesBracket, FuturesMarket, FuturesOrder, FuturesPosition, FuturesTrade};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

pub use admin_futures_funding_rates::AdminFuturesFundingRates;
pub use admin_futures_insurance_flows::AdminFuturesInsuranceFlows;
pub use admin_futures_insurance_fund::AdminFuturesInsuranceFund;
pub use admin_futures_liquidations::AdminFuturesLiquidations;
pub use admin_futures_markets::AdminFuturesMarkets;
pub use admin_futures_positions::AdminFuturesPositions;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
pub use get_futures_depth::GetFuturesDepth;
pub use get_futures_margin_type::GetFuturesMarginType;
pub use get_futures_position_mode::GetFuturesPositionMode;
use oxb_infra_realtime::Sender;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
pub use oxb_mod_apikeys_port::{ApiPrincipal, KeyRequest, SignedRequest};
pub use oxb_mod_ledger_port::{EntryKind, NewHold, Side as LedgerSide};
pub use set_futures_margin_type::{SetFuturesMarginType, SetFuturesMarginTypeInput};
pub use set_futures_position_mode::{SetFuturesPositionMode, SetFuturesPositionModeInput};
use uuid::Uuid;

use crate::domain::{
    Admission, Answer, EngineOrder, Figures, FillEffect, LiquidationFill, LiquidationSettled,
    MarginOrder, MarketSpec, PositionState, RestingReduceOnly, RiskSpec, Side,
};

/// An account of a futures ledger posting, in the futures wallet of the settle asset (FUT-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FundsAccount {
    /// The member's `available` (free collateral, RSK-12).
    Available(Uuid),
    /// The member's `locked`: order holds and position margins.
    Locked(Uuid),
    /// The `locked` account of an open hold of the member; a debit takes that part of the hold
    /// (LED-13).
    Hold { member: Uuid, hold: Uuid },
    /// A system account (`fees`, `pnl:<SYMBOL>`, `insurance:<ASSET>`).
    System(String),
}

/// One posting of a futures entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundsPosting {
    pub account: FundsAccount,
    pub side: LedgerSide,
    /// Settle minor units, > 0.
    pub amount: i128,
}

/// One balanced entry in the futures wallet of `asset_id` (real book).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundsEntry {
    pub idempotency_key: String,
    pub kind: EntryKind,
    pub reference: Option<String>,
    pub asset_id: Uuid,
    pub postings: Vec<FundsPosting>,
}

/// The member funds of the futures wallet (LED-10, LED-11, LED-13, RSK-12), on the caller's
/// transaction so the orders, positions and their money commit together. `oxb_app` implements
/// it over the ledger (ENG-583).
#[async_trait]
pub trait Funds: Send + Sync {
    /// Places a hold; `INSUFFICIENT_FUNDS` when available is short. Returns the hold id.
    async fn hold(&self, tx: &mut Tx<'_>, hold: &NewHold) -> Result<Uuid, AppError>;

    /// Releases what a hold has left back to available; a closed or unknown hold is a no-op.
    async fn release(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        idempotency_key: &str,
    ) -> Result<(), AppError>;

    /// The member's `available` in the futures wallet of `asset_id`: the free collateral (RSK-12).
    async fn available(
        &self,
        tx: &mut Tx<'_>,
        member: Uuid,
        asset_id: Uuid,
    ) -> Result<i128, AppError>;

    /// Posts `entry`, taking the parts of the holds its `Hold` postings name (LED-13). A key used
    /// before posts nothing (LED-20).
    async fn post(&self, tx: &mut Tx<'_>, entry: &FundsEntry) -> Result<(), AppError>;

    /// The balance of the system account `name` (`insurance:<ASSET>`) in the futures wallet of
    /// `asset_id`; it may be below zero (LED-6, RSK-26).
    async fn system_balance(
        &self,
        tx: &mut Tx<'_>,
        name: &str,
        asset_id: Uuid,
    ) -> Result<i128, AppError>;
}

/// The perp matching shards (FUT-6, SPT-23, SPT-26): commands appended to `cmd.perp.<shard>` and
/// the event records of `evt.perp.<shard>`, in the module's types. `oxb_app` implements it over
/// the event log and `oxb_engine_matching` (ENG-581, ENG-583). Failures of the log are 503
/// `ENGINE_UNAVAILABLE`.
#[async_trait]
pub trait Matching: Send + Sync {
    /// Commands appended to `shard` and not yet answered (EXC-28).
    async fn backlog(&self, shard: u32) -> Result<u64, AppError>;

    /// The sequence of the last command appended to `shard` (0 when none): every place command
    /// stored so far is at or below it (FUT-12, the sweep of `pending` orders).
    async fn head(&self, shard: u32) -> Result<u64, AppError>;

    /// Appends `Open { symbol, spec }` (zero fee rates, FUT-13); returns its sequence.
    async fn open(&self, shard: u32, symbol: &str, spec: &MarketSpec) -> Result<u64, AppError>;

    /// Appends the place command of `order` (`PlaceUntil` its deadline, FUT-12); returns its
    /// sequence once durable.
    async fn place(&self, shard: u32, symbol: &str, order: &EngineOrder) -> Result<u64, AppError>;

    /// Appends the place command of a fired conditional order under `msg_id` (FUT-7, EXC-21): a
    /// repeat returns the sequence of the first append and adds nothing.
    async fn place_as(
        &self,
        shard: u32,
        symbol: &str,
        order: &EngineOrder,
        msg_id: &str,
    ) -> Result<u64, AppError>;

    /// Appends a cancel of `order` by `member`.
    async fn cancel(
        &self,
        shard: u32,
        symbol: &str,
        order: u64,
        member: Uuid,
    ) -> Result<u64, AppError>;

    /// Appends a cancel of every resting order of `member` on `symbol`.
    async fn cancel_all(&self, shard: u32, symbol: &str, member: Uuid) -> Result<u64, AppError>;

    /// The event record of command `seq`, or `None` when it is not there within `wait`.
    async fn answer(
        &self,
        shard: u32,
        seq: u64,
        wait: std::time::Duration,
    ) -> Result<Option<Answer>, AppError>;

    /// The event records of `shard` from sequence `from` on, then each new one.
    async fn answers(&self, shard: u32, from: u64) -> Result<Box<dyn Answers>, AppError>;
}

/// A reader of event records ([`Matching::answers`]).
#[async_trait]
pub trait Answers: Send {
    /// The next record; `None` once the reader ended.
    async fn next(&mut self) -> Option<Result<Answer, AppError>>;
}

/// The position and margin math of `oxb_engine_risk` (FUT-5, FUT-9, RSK-2..13), in the module's
/// types. `oxb_app` implements it (a module never depends on an engine, ENG-581). Every call is
/// pure; a refusal is the API error of its rule.
pub trait Risk: Send + Sync {
    /// Admits an order against the member's position and free collateral (FUT-9, RSK-7): a
    /// reduce-only order on a flat or same-side position → `REDUCE_ONLY_REJECTED`, else resized
    /// down to the position; then `LEVERAGE_TOO_HIGH` / `INSUFFICIENT_MARGIN`.
    ///
    /// # Errors
    /// As above.
    fn admit(
        &self,
        spec: &RiskSpec,
        position: &PositionState,
        order: &MarginOrder,
        free: i128,
    ) -> Result<Admission, AppError>;

    /// Applies a fill of `lots` at `ticks` on `side` to `position` (RSK-4, RSK-5).
    ///
    /// # Errors
    /// An internal error on a broken position or overflow.
    fn fill(
        &self,
        spec: &RiskSpec,
        position: &PositionState,
        side: Side,
        ticks: u64,
        lots: u64,
    ) -> Result<FillEffect, AppError>;

    /// Sets the leverage (RSK-10); returns the margin to add from free collateral.
    ///
    /// # Errors
    /// `LEVERAGE_TOO_HIGH`, `INSUFFICIENT_MARGIN`, `VALIDATION_FAILED` for leverage 0.
    fn set_leverage(
        &self,
        spec: &RiskSpec,
        position: &PositionState,
        mark: u64,
        leverage: u32,
        free: i128,
    ) -> Result<i128, AppError>;

    /// The most margin `removeMargin` may take at `mark` (RSK-11).
    ///
    /// # Errors
    /// An internal error on overflow.
    fn removable(
        &self,
        spec: &RiskSpec,
        position: &PositionState,
        mark: u64,
    ) -> Result<i128, AppError>;

    /// The position's figures at `mark` (RSK-2, RSK-3, RSK-13).
    ///
    /// # Errors
    /// An internal error on overflow.
    fn figures(
        &self,
        spec: &RiskSpec,
        position: &PositionState,
        mark: u64,
    ) -> Result<Figures, AppError>;

    /// The margin an open order holds at `leverage` (RSK-7, RSK-10): the initial margin of its
    /// opening lots against `position` plus the taker fee, at the order's margin price.
    ///
    /// # Errors
    /// An internal error on overflow or a broken position.
    fn order_margin(
        &self,
        spec: &RiskSpec,
        position: &PositionState,
        order: &MarginOrder,
        leverage: u32,
    ) -> Result<i128, AppError>;

    /// Settles one fill of a liquidation order of `position` (RSK-21, RSK-22, RSK-25).
    ///
    /// # Errors
    /// An internal error for a fill larger than the position, a flat position or overflow.
    fn settle_liquidation(
        &self,
        spec: &RiskSpec,
        position: &PositionState,
        fill: &LiquidationFill,
    ) -> Result<LiquidationSettled, AppError>;

    /// The ADL queue quintile (RSK-52) of each of `positions` at `mark`, in their order: among
    /// the positions of the same direction in `positions`, by `PnL` % × effective leverage, 5 for
    /// the first fifth of the queue down to 1; 0 for a position not in profit or flat.
    ///
    /// # Errors
    /// An internal error on a broken position or overflow.
    fn adl_quintiles(
        &self,
        spec: &RiskSpec,
        positions: &[PositionState],
        mark: u64,
    ) -> Result<Vec<u8>, AppError>;

    /// The ids of the member's resting reduce-only `orders` (oldest first) that `position` leaves
    /// too large and that are cancelled (FUT-10).
    ///
    /// # Errors
    /// An internal error on a broken position.
    fn reduce_only_excess(
        &self,
        position: &PositionState,
        orders: &[RestingReduceOnly],
    ) -> Result<Vec<u64>, AppError>;
}

/// One funding time of a symbol (RSK-32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundingRateRow {
    pub funding_time: i64,
    /// The rate as a decimal string, `None` when skipped.
    pub rate: Option<String>,
    /// The mark at the funding time, ticks.
    pub mark_ticks: Option<u64>,
    /// Why nothing was paid (`noMark`, `noSamples`, `late`).
    pub skipped: Option<String>,
}

/// The risk service's published figures (RSK-8, RSK-32): the newest mark of a symbol and its
/// funding history. [`LogFeeds`] implements it over the mark and funding logs (ENG-583).
#[async_trait]
pub trait Feeds: Send + Sync {
    /// The newest mark of `symbol`, ticks; `None` before the first.
    async fn mark(&self, symbol: &str) -> Result<Option<u64>, AppError>;

    /// The newest `first` funding times of `symbol`, newest first.
    async fn funding(&self, symbol: &str, first: usize) -> Result<Vec<FundingRateRow>, AppError>;
}

/// The public depth of the perp books (FUT-20, MKD-12, MKD-13): the snapshot the market-data feeds
/// keep. `oxb_app` implements it over `oxb_mod_marketdata_port` (ENG-583).
#[async_trait]
pub trait Depth: Send + Sync {
    /// The top levels of `symbol`; `None` while the feed has not seen the symbol.
    async fn snapshot(&self, symbol: &str) -> Result<Option<GetFuturesDepth>, AppError>;
}

/// The check of a signed compat request (XAP-7, XAP-30): `oxb_app` implements it over the apikeys
/// module's `SignedRequests` (ENG-583).
#[async_trait]
pub trait Signer: Send + Sync {
    /// Verifies `req` and counts it against the rate limits; the principal it acts for.
    async fn verify(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError>;

    /// Authenticates `req` by its API key alone, with no signature (XAP-35, XAP-37: the listen
    /// key calls), and counts it against the rate limits; the principal it acts for.
    async fn verify_key(&self, req: &KeyRequest) -> Result<ApiPrincipal, AppError>;
}

/// The engine side of the gateway: the shards and their layout (EXC-23, EXC-28).
pub struct Engine {
    /// The perp matching shards.
    pub matching: Arc<dyn Matching>,
    /// `ENGINE_SHARDS`: symbol → shard (perp symbols run on the perp engine of that shard).
    pub shards: BTreeMap<String, u32>,
    /// `ENGINE_MAX_INFLIGHT`.
    pub max_inflight: usize,
    /// `LIQ_FEE_BPS`: the liquidation fee of a fill that closes a liquidated position (RSK-27).
    pub liq_fee_bps: u32,
    /// `FUTURES_PLACE_TTL_S`: a place command's deadline is the order's creation plus this
    /// (FUT-12).
    pub place_ttl: std::time::Duration,
}

/// The audit row of a staff action, written in the caller's transaction (ENG-583; `oxb_app`
/// forwards to the admin `AuditProvider`).
#[async_trait]
pub trait Audit: Send + Sync {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError>;
}

/// The settle asset of the perps and its insurance fund account (RSK-21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundAsset {
    pub id: Uuid,
    /// `USDT`: the fund account is `insurance:<code>`.
    pub code: String,
    pub scale: u32,
}

/// One ledger entry as the risk pages see it (XAD-32): its kind, what it moved in total and what
/// it did to the insurance fund.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundFlow {
    pub entry_id: Uuid,
    pub created_at: DateTime<Utc>,
    /// `liquidation`, `funding`, `insurance` or `adjustment`.
    pub kind: String,
    pub reference: Option<String>,
    /// Change of the fund's balance, minor units, signed (RSK-26).
    pub fund_delta: i128,
    /// What the entry moved, the sum of its debits, minor units.
    pub volume: i128,
}

/// The ledger's insurance fund, read-only (XAD-32): `oxb_app` implements it over the ledger
/// tables (ENG-583).
#[async_trait]
pub trait Book: Send + Sync {
    /// The balance of the fund account `insurance:<code>`, minor units; 0 before its first entry.
    async fn fund_balance(&self, asset: &FundAsset) -> Result<i128, AppError>;

    /// The entries newest first: the ones that touched the fund, or every `liquidation` entry;
    /// `after` is the `(created_at, entry id)` of the last row of the previous page.
    async fn fund_entries(
        &self,
        asset: &FundAsset,
        liquidations: bool,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Result<Vec<FundFlow>, AppError>;
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    funds: Arc<dyn Funds>,
    engine: Engine,
    risk: Arc<dyn Risk>,
    feeds: Arc<dyn Feeds>,
    audit: Arc<dyn Audit>,
    book: Arc<dyn Book>,
    depth: Arc<dyn Depth>,
    realtime: Arc<dyn Sender>,
    guards: Arc<oxb_kernel_http::Guards>,
    /// Symbols this process has sent `Open` for.
    opened: Mutex<BTreeSet<String>>,
}

impl UseCases {
    /// Binds the use cases to their components.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        funds: Arc<dyn Funds>,
        engine: Engine,
        risk: Arc<dyn Risk>,
        feeds: Arc<dyn Feeds>,
        audit: Arc<dyn Audit>,
        book: Arc<dyn Book>,
        depth: Arc<dyn Depth>,
        realtime: Arc<dyn Sender>,
        guards: Arc<oxb_kernel_http::Guards>,
    ) -> Self {
        Self {
            db,
            clock,
            funds,
            engine,
            risk,
            feeds,
            audit,
            book,
            depth,
            realtime,
            guards,
            opened: Mutex::new(BTreeSet::new()),
        }
    }

    /// One projector per shard of `ENGINE_SHARDS` (FUT-13).
    pub fn projectors(&self) -> Vec<Projector> {
        let shards: BTreeSet<u32> = self.engine.shards.values().copied().collect();
        shards
            .into_iter()
            .map(|shard| {
                Projector::new(
                    self.db.clone(),
                    self.clock.clone(),
                    self.engine.matching.clone(),
                    self.funds.clone(),
                    self.risk.clone(),
                    self.realtime.clone(),
                    shard,
                    self.engine.liq_fee_bps,
                )
            })
            .collect()
    }
}

impl UseCases {
    /// The clock the compat API stamps its answers with.
    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl oxb_kernel_http::GuardState for UseCases {
    fn guards(&self) -> &oxb_kernel_http::Guards {
        &self.guards
    }
}
