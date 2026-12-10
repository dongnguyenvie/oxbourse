//! The use cases of the binary module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx or another module (ENG-583).

mod admin_binary;
mod advance_rounds_job;
mod place_binary_order;

pub use admin_binary::{
    ACTION_SYMBOL_UPDATE, AdminMeta, AdminRepository, AdminRound, AdminSymbol,
    ENTITY_BINARY_SYMBOL, POOL_DAYS_DEFAULT, PoolReport, PoolRow, ROUND_STATUSES, RoundCursor,
    RoundFilter, SymbolEdit,
};
pub use binary_rounds::BinaryRoundsFilter;
pub use my_binary_orders::MyBinaryOrdersFilter;
pub use place_binary_order::{PlaceBinaryOrder, PlacedBinaryOrder};
pub use publish::{ORDER_EVENT, ROUND_EVENT, round_stream};
mod binary_rounds;
mod my_binary_orders;
mod publish;
mod settle_rounds;

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_audit::AuditWriter;
use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_infra_realtime::{Sender, StreamSender};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError, Tx};
use oxb_kernel_http::{GuardState, Guards};
use oxb_kernel_money::{Amount, Decimal};
use oxb_mod_ledger_port::{AssetRef, Book};
use uuid::Uuid;

use crate::domain::orders::Side;
use crate::domain::rounds::{IndexTick, RoundTimes};
use crate::domain::settlement::{OrderSide, OrderStatus};

/// What the module needs of market data: the index ticks of a symbol (MKD-2, MKD-4).
#[async_trait]
pub trait IndexTicks: Send + Sync {
    /// The first tick of `index_symbol` (e.g. `BTC-USDT`) at or after `at`, or `None` while the
    /// index log has none.
    async fn first_at_or_after(
        &self,
        index_symbol: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<IndexTick>, AppError>;
}

/// An enabled symbol as the scheduler sees it (table `binary_symbols`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerSymbol {
    pub id: Uuid,
    pub round_seconds: i64,
}

/// A round past one of its boundaries, with the index it is priced on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueRound {
    pub id: Uuid,
    pub index_symbol: String,
    /// `locks_at` of a round due to lock, `settles_at` of a round due to settle.
    pub boundary: DateTime<Utc>,
}

/// The rounds of `binary_rounds` as the scheduler moves them (BIN-2, BIN-3, BIN-14). Every
/// transition is guarded on the status it leaves, so a run repeated or racing another changes a
/// round once (ENG-588).
#[async_trait]
pub trait RoundRepository: Send + Sync {
    /// The enabled symbols.
    async fn enabled_symbols(&self, conn: Conn<'_>) -> Result<Vec<SchedulerSymbol>, DbError>;

    /// Creates the round of `symbol` at `times` as `scheduled` with the symbol's payout rate, unless
    /// the symbol already has one at `opens_at`.
    async fn ensure_round(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        symbol_id: Uuid,
        times: RoundTimes,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// `scheduled` rounds with `opens_at` ≤ `now` < `locks_at` become `open`, the symbol's payout
    /// rate copied onto them (BIN-18); `scheduled` rounds already past `locks_at` (the scheduler was
    /// down) never took an order and become `void`. Returns the ids of the rounds it changed.
    async fn open_due(&self, conn: Conn<'_>, now: DateTime<Utc>) -> Result<Vec<Uuid>, DbError>;

    /// `open` rounds with `locks_at` ≤ `now`, oldest first.
    async fn due_to_lock(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<DueRound>, DbError>;

    /// `locked` rounds with `settles_at` ≤ `now`, oldest first.
    async fn due_to_settle(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<DueRound>, DbError>;

    /// `open` → `locked` with the open price and its tick; false when the round was not `open`.
    async fn lock(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        tick: &IndexTick,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    /// `locked` → `settling` with the close price and its tick; false when the round was not
    /// `locked`.
    async fn begin_settle(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        tick: &IndexTick,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    /// `open` or `locked` → `void` (BIN-14); false when the round was in neither.
    async fn void(&self, conn: Conn<'_>, id: Uuid, now: DateTime<Utc>) -> Result<bool, DbError>;
}

/// A round with its symbol, as an order sees it (tables `binary_rounds`, `binary_symbols`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BetRound {
    pub id: Uuid,
    pub symbol_id: Uuid,
    pub symbol_code: String,
    pub symbol_enabled: bool,
    /// The database value of the round status (BIN-18).
    pub status: String,
    pub locks_at: DateTime<Utc>,
    /// The payout rate copied at open, `"0.8500"` (BIN-18).
    pub payout_rate: String,
    pub min_stake: i128,
    pub max_stake: i128,
    pub max_exposure: i128,
    /// Σ potential payouts of the UP orders of the book asked for (BIN-15, PAP-7).
    pub up_potential: i128,
    /// Σ potential payouts of the DOWN orders of the book asked for (BIN-15, PAP-7).
    pub down_potential: i128,
}

/// A stored order (table `binary_orders`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderRow {
    pub id: Uuid,
    pub round_id: Uuid,
    pub symbol_code: String,
    pub book: Book,
    pub side: Side,
    pub stake: i128,
    pub payout_rate: String,
    /// The database value of the order status (BIN-18).
    pub status: String,
    pub created_at: DateTime<Utc>,
}

/// An order to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOrder {
    pub id: Uuid,
    pub user_id: Uuid,
    pub round_id: Uuid,
    pub symbol_id: Uuid,
    pub book: Book,
    pub side: Side,
    pub stake: i128,
    pub payout_rate: String,
    pub idempotency_key: String,
    pub now: DateTime<Utc>,
}

/// The tables `binary_rounds` and `binary_orders` as an order uses them (BIN-10, BIN-15).
#[async_trait]
pub trait OrderRepository: Send + Sync {
    /// The round with its symbol and the totals of `book`, locked until the transaction ends so
    /// that two orders on one round check the exposure one after the other (BIN-15); `None` when
    /// the round does not exist.
    async fn lock_round(
        &self,
        tx: &mut Tx<'_>,
        round_id: Uuid,
        book: Book,
    ) -> Result<Option<BetRound>, DbError>;

    /// The order of the member with that idempotency key, if any (LED-20).
    async fn find_order(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        idempotency_key: &str,
    ) -> Result<Option<OrderRow>, DbError>;

    /// Stores the order as `open`; false when the member already has an order with the key.
    async fn insert_order(&self, tx: &mut Tx<'_>, order: &NewOrder) -> Result<bool, DbError>;

    /// Adds an accepted order to the round's totals of its book: its stake and `potential` payout
    /// on its side (BIN-15, PAP-7).
    async fn add_exposure(
        &self,
        tx: &mut Tx<'_>,
        order: &NewOrder,
        potential: i128,
    ) -> Result<(), DbError>;
}

/// The stake entry to post (BIN-10): `stake` from the member's `binary` wallet to the `binary_pool`
/// system account of the same book (PAP-7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StakeEntry {
    pub member_id: Uuid,
    pub asset_id: Uuid,
    pub book: Book,
    /// Minor units, > 0.
    pub amount: i128,
    pub idempotency_key: String,
    /// The order id.
    pub reference: String,
}

/// One settlement entry to post (BIN-12, BIN-23): `amount` from the `binary_pool` system account
/// to the member's `binary` wallet, `available`, in `book` and the asset of `asset_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payout {
    pub member_id: Uuid,
    pub book: Book,
    pub asset_id: Uuid,
    /// Minor units, > 0.
    pub amount: Amount,
    /// `binary:<roundId>:<orderId>` (LED-20).
    pub idempotency_key: String,
    /// The order id.
    pub reference: String,
}

/// What the module needs of the ledger: the quote asset, the stake entry and the payout entry.
#[async_trait]
pub trait BinaryLedger: Send + Sync {
    /// The quote asset (`USDT`); an internal error when the registry has none.
    async fn asset(&self, conn: Conn<'_>) -> Result<AssetRef, AppError>;

    /// Posts the `binary_stake` entry on the caller's transaction (LED-2, LED-20); a short wallet
    /// → `INSUFFICIENT_FUNDS` (LED-6).
    async fn post_stake(&self, tx: &mut Tx<'_>, entry: &StakeEntry) -> Result<(), AppError>;

    /// The id of the asset with `code`, enabled or not: settlement of orders already staked
    /// ignores `enabled` (BIN-13, BIN-14, WAL-2); `None` when the registry has none.
    async fn asset_id(&self, conn: Conn<'_>, code: &str) -> Result<Option<Uuid>, AppError>;

    /// Posts the payout as one `binary_payout` entry on the caller's transaction; a key posted
    /// before with the same payload writes nothing (LED-20).
    async fn post_payout(&self, tx: &mut Tx<'_>, payout: &Payout) -> Result<(), AppError>;
}

/// A round with orders to settle: `settling`, or `void` with `open` orders (BIN-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundToSettle {
    pub id: Uuid,
    pub symbol_code: String,
    pub void: bool,
    pub open_price: Option<Decimal>,
    pub close_price: Option<Decimal>,
}

/// An `open` order of a round as settlement reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenOrder {
    pub id: Uuid,
    pub user_id: Uuid,
    pub book: Book,
    pub side: OrderSide,
    pub stake: Amount,
    pub payout_rate: Decimal,
}

/// The rows settlement reads and writes (`binary_rounds`, `binary_orders`, BIN-13). Every write is
/// guarded on the status it leaves, so a repeated or concurrent run settles an order once.
#[async_trait]
pub trait SettlementRepository: Send + Sync {
    /// `settling` rounds and `void` rounds with `open` orders, oldest first.
    async fn rounds_to_settle(
        &self,
        conn: Conn<'_>,
        limit: i64,
    ) -> Result<Vec<RoundToSettle>, DbError>;

    /// Up to `limit` `open` orders of the round, oldest first.
    async fn open_orders(
        &self,
        conn: Conn<'_>,
        round_id: Uuid,
        limit: i64,
    ) -> Result<Vec<OpenOrder>, DbError>;

    /// Locks the order until the transaction ends if it is still `open`; false when it is not, or
    /// another run holds it.
    async fn lock_open_order(&self, tx: &mut Tx<'_>, order_id: Uuid) -> Result<bool, DbError>;

    /// `open` → `status` with `payout` and `settled_at`; false when the order was not `open`.
    async fn close_order(
        &self,
        tx: &mut Tx<'_>,
        order_id: Uuid,
        status: OrderStatus,
        payout: Amount,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    /// `settling` → `settled` once the round has no `open` order (BIN-13); false otherwise.
    async fn finish_round(
        &self,
        conn: Conn<'_>,
        round_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
}

/// A round as `listBinaryRounds` and the `binary.round` stream show it (BIN-16). Money is in minor units
/// and prices are decimal strings without trailing zeros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundView {
    pub id: Uuid,
    pub symbol_code: String,
    /// The database value of the round status (BIN-18).
    pub status: String,
    pub opens_at: DateTime<Utc>,
    pub locks_at: DateTime<Utc>,
    pub settles_at: DateTime<Utc>,
    /// `"0.8500"`.
    pub payout_rate: String,
    pub open_price: Option<String>,
    pub open_tick_id: Option<String>,
    pub close_price: Option<String>,
    pub close_tick_id: Option<String>,
    pub up_stake: String,
    pub down_stake: String,
}

/// An order of a member as `listMyBinaryOrders` and the `binary.order` event show it (BIN-16), with the
/// boundaries and prices of its round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderView {
    pub id: Uuid,
    pub user_id: Uuid,
    pub round_id: Uuid,
    pub symbol_code: String,
    /// `real` or `paper`.
    pub book: String,
    /// `up` or `down`.
    pub side: String,
    pub stake: String,
    pub payout_rate: String,
    /// The database value of the order status (BIN-18).
    pub status: String,
    /// What settlement paid, `None` while `open` (BIN-23).
    pub payout: Option<String>,
    pub created_at: DateTime<Utc>,
    pub settled_at: Option<DateTime<Utc>>,
    pub round_status: String,
    pub locks_at: DateTime<Utc>,
    pub settles_at: DateTime<Utc>,
    pub open_price: Option<String>,
    pub close_price: Option<String>,
}

/// What narrows `listBinaryRounds`; `None` is no filter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoundQuery {
    pub symbol: Option<String>,
    pub status: Option<String>,
}

/// What narrows `listMyBinaryOrders`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderQuery {
    /// `real` or `paper`.
    pub book: String,
    pub symbol: Option<String>,
    pub status: Option<String>,
}

/// The read side of the module (BIN-16) and the per-member counter of `binary.order` (XAP-21).
#[async_trait]
pub trait ViewRepository: Send + Sync {
    /// Rounds, newest `opens_at` first, after the keyset `after`.
    async fn rounds(
        &self,
        conn: Conn<'_>,
        query: &RoundQuery,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Result<Vec<RoundView>, DbError>;

    /// One round, `None` when it does not exist.
    async fn round(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<RoundView>, DbError>;

    /// The member's orders, newest first, after the keyset `after`.
    async fn orders(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        query: &OrderQuery,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Result<Vec<OrderView>, DbError>;

    /// One order, `None` when it does not exist.
    async fn order(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<OrderView>, DbError>;

    /// The next `binary.order` sequence of the member, taken on the transaction that changes the
    /// order so that the numbers follow the commits (XAP-21).
    async fn next_event_seq(&self, tx: &mut Tx<'_>, user_id: Uuid) -> Result<i64, DbError>;

    /// Whether the member has a real-book order placed at or after `since` that settlement
    /// decided (`won`, `lost` or `tie`; a `void` or `open` one is not): the binary half of the
    /// trade that clears `UNTRADED_DEPOSIT` (WAL-26).
    async fn settled_real_stake_since(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    /// Whether the member has an `open` order on the paper book (PAP-6), read on `conn` (the
    /// caller's transaction, so the paper reset sees what it commits with).
    async fn open_paper_stake(&self, conn: Conn<'_>, user_id: Uuid) -> Result<bool, DbError>;
}

/// The use cases of the module on their shared components.
// `jobs` and `events` are read by the use cases later phases add.
#[allow(dead_code)]
pub struct UseCases {
    pub(crate) db: Db,
    pub(crate) clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
    guards: Arc<Guards>,
    rounds: Arc<dyn RoundRepository>,
    pub(crate) orders: Arc<dyn OrderRepository>,
    pub(crate) ledger: Arc<dyn BinaryLedger>,
    index: Arc<dyn IndexTicks>,
    settlement: Arc<dyn SettlementRepository>,
    pub(crate) views: Arc<dyn ViewRepository>,
    /// `binary.order` to the member (XAP-20).
    realtime: Arc<dyn Sender>,
    /// The public `binary.round.<symbol>` streams (MKD-20).
    streams: Arc<dyn StreamSender>,
    pub(crate) admin: Arc<dyn AdminRepository>,
    pub(crate) audit: Arc<dyn AuditWriter>,
}

impl UseCases {
    /// Binds the use cases to their components.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        jobs: Arc<dyn Queue>,
        events: Arc<dyn Publisher>,
        guards: Arc<Guards>,
        rounds: Arc<dyn RoundRepository>,
        orders: Arc<dyn OrderRepository>,
        ledger: Arc<dyn BinaryLedger>,
        index: Arc<dyn IndexTicks>,
        settlement: Arc<dyn SettlementRepository>,
        views: Arc<dyn ViewRepository>,
        realtime: Arc<dyn Sender>,
        streams: Arc<dyn StreamSender>,
        admin: Arc<dyn AdminRepository>,
        audit: Arc<dyn AuditWriter>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
            guards,
            rounds,
            orders,
            ledger,
            index,
            settlement,
            views,
            realtime,
            streams,
            admin,
            audit,
        }
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
