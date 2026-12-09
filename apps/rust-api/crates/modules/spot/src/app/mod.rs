//! The use cases of the spot module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx. The gateway (SPT-3, SPT-11, XAP-5) is in `gateway`, the projection of the engine
//! events (SPT-13) in [`projector`].

mod admin_create_spot_market;
mod admin_mm_bot;
mod admin_set_status;
mod audit;
mod cancel_all_spot_orders;
mod cancel_spot_order;
pub mod data;
mod gateway;
mod get_spot_depth;
mod get_spot_order;
mod list_spot_markets;
mod list_spot_my_trades;
mod list_spot_open_orders;
mod list_spot_order_history;
pub mod matching_ledger;
pub mod matching_service;
mod matching_shard;
mod matching_store;
mod place_spot_order;
pub mod projector;
mod sweep_pending_orders_job;
mod view;

pub use cancel_all_spot_orders::{CancelAllSpotOrders, CancelAllSpotOrdersInput};
pub use cancel_spot_order::CancelSpotOrder;
pub(crate) use gateway::market_of;
pub use get_spot_order::GetSpotOrder;
pub use list_spot_markets::ListSpotMarkets;
pub use list_spot_my_trades::ListSpotMyTrades;
pub use list_spot_open_orders::ListSpotOpenOrders;
pub use list_spot_order_history::ListSpotOrderHistory;
pub use place_spot_order::{PlaceSpotOrder, PlaceSpotOrderInput};
pub use projector::Projector;
pub use sweep_pending_orders_job::Swept;
pub use view::{SpotOrder, SpotTrade};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

pub use admin_create_spot_market::{AdminCreateSpotMarket, AdminCreateSpotMarketInput};
pub use admin_mm_bot::{AdminMmBot, MmInventory};
use async_trait::async_trait;
pub use audit::Meta;
pub use get_spot_depth::GetSpotDepth;
use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use oxb_kernel_platform::BackgroundTask;
pub use oxb_mod_admin_port::StaffAction;
pub use oxb_mod_apikeys_port::{ApiPrincipal, KeyRequest, RateClass, SignedRequest};
pub use oxb_mod_ledger_port::NewHold;
use uuid::Uuid;

use crate::domain::{Answer, EngineOrder, MarketSpec};

/// The member funds the gateway holds (LED-10, LED-11), on the caller's transaction so an order
/// row and its hold commit together. `oxb_app` implements it over the ledger (ENG-583).
#[async_trait]
pub trait Funds: Send + Sync {
    /// Places a hold; `INSUFFICIENT_FUNDS` when available is short. Returns the hold id.
    async fn hold(&self, tx: &mut Tx<'_>, hold: &NewHold) -> Result<Uuid, AppError>;

    /// Releases a hold back to available; a closed or unknown hold is a no-op (LED-11).
    async fn release(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        idempotency_key: &str,
    ) -> Result<(), AppError>;
}

/// One asset of the registry as the markets need it (WAL-2, XAD-21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRef {
    pub id: Uuid,
    pub code: String,
    /// Ledger decimals, fixed at creation (WAL-3).
    pub scale: i16,
    pub enabled: bool,
}

/// The asset registry (WAL-2..4): the assets a market is made of. `oxb_app` implements it over
/// `oxb_mod_assets` (ENG-583).
#[async_trait]
pub trait Assets: Send + Sync {
    /// The asset of `id`, enabled or not; `None` when there is none.
    async fn asset(&self, id: Uuid) -> Result<Option<AssetRef>, AppError>;
}

/// The audit row of a staff action, written in the caller's transaction (ENG-583; `oxb_app`
/// forwards to the admin `AuditProvider`).
#[async_trait]
pub trait Audit: Send + Sync {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError>;
}

/// The check of a signed compat request (XAP-7, XAP-30): `oxb_app` implements it over the
/// apikeys module's `SignedRequests` (ENG-583).
#[async_trait]
pub trait Signer: Send + Sync {
    /// Verifies `req` and counts it against the rate limits; the principal it acts for.
    async fn verify(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError>;

    /// Authenticates `req` by its API key alone, with no signature (XAP-35: the listen key
    /// calls), and counts it against the rate limits; the principal it acts for.
    async fn verify_key(&self, req: &KeyRequest) -> Result<ApiPrincipal, AppError>;

    /// Counts one request of `class` of a bearer-session member against the member's and the IP's
    /// limits (XAP-4), the counters signed requests share.
    async fn limit(
        &self,
        member_id: uuid::Uuid,
        client_ip: &str,
        class: RateClass,
    ) -> Result<(), AppError>;
}

/// One asset balance of a member, in whole units as decimal text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletBalance {
    /// The asset code, such as `USDT`.
    pub asset: String,
    /// Available to trade.
    pub free: String,
    /// Locked in holds.
    pub locked: String,
}

/// The member's balances and the asset codes (XAP-30 `account`, `exchangeInfo`): `oxb_app`
/// implements it over the ledger and the assets registry (ENG-583).
#[async_trait]
pub trait Wallet: Send + Sync {
    /// Asset id to code, for every asset of the registry.
    async fn asset_codes(&self) -> Result<BTreeMap<Uuid, String>, AppError>;

    /// The member's spot-wallet balances on the real book, zero ones left out.
    async fn balances(&self, member: Uuid) -> Result<Vec<WalletBalance>, AppError>;
}

/// Private realtime frames to one member (XAP-20, SPT-29): `oxb_app` implements it over the
/// realtime hub (ENG-583). A failed send is the caller's to log, never to fail on.
#[async_trait]
pub trait Notify: Send + Sync {
    /// Sends `{ "type": kind, "data" }` to every socket of `member`.
    async fn send(&self, member: Uuid, kind: &str, data: serde_json::Value)
    -> Result<(), AppError>;
}

/// The spot matching shards (SPT-14, SPT-23, SPT-26): commands appended to `cmd.spot.<shard>`
/// and the event records of `evt.spot.<shard>`, in the module's types. `oxb_app` implements it
/// over the event log and `oxb_engine_matching` (ENG-581, ENG-583). Failures of the log are
/// 503 `ENGINE_UNAVAILABLE`.
#[async_trait]
pub trait Matching: Send + Sync {
    /// True when `shard` lags `max_inflight` or more commands behind (EXC-28): the one busy
    /// check, `oxb_mod_spot::app::matching_service::engine_busy`.
    async fn busy(&self, shard: u32, max_inflight: usize) -> Result<bool, AppError>;

    /// The sequence of the last command appended to `shard` (0 when none): every place command
    /// stored so far is at or below it (SPT-14, the sweep of `pending` orders).
    async fn head(&self, shard: u32) -> Result<u64, AppError>;

    /// Appends `Open { symbol, spec }`; returns its sequence.
    async fn open(&self, shard: u32, symbol: &str, spec: &MarketSpec) -> Result<u64, AppError>;

    /// Appends the place command of `order`; returns its sequence once durable.
    async fn place(&self, shard: u32, symbol: &str, order: &EngineOrder) -> Result<u64, AppError>;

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

/// The public depth of the books (MKD-12, MKD-13): the feed that reads the event records and the
/// snapshot it serves. `oxb_app` implements it over `oxb_app::marketdata` (ENG-581, ENG-583).
#[async_trait]
pub trait Depth: Send + Sync {
    /// The top levels of `symbol`; `None` while the feed has not seen the symbol.
    async fn snapshot(&self, symbol: &str) -> Result<Option<GetSpotDepth>, AppError>;

    /// The feed of each shard in `shards`: it builds the books from the event records and
    /// publishes `depth.<symbol>`, `trades.<symbol>` and `ticker.<symbol>` (MKD-20).
    fn feeds(&self, shards: &[u32]) -> Vec<BackgroundTask>;
}

/// A reader of event records ([`Matching::answers`]).
#[async_trait]
pub trait Answers: Send {
    /// The next record; `None` once the reader ended.
    async fn next(&mut self) -> Option<Result<Answer, AppError>>;
}

/// What the admin console shows of the market-maker bot (XAD-22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmSettings {
    /// `MM_ENABLED`.
    pub enabled: bool,
    /// The kill switch is raised: the bot cancels everything and stays out (PAP-12).
    pub killed: bool,
    /// `MM_MEMBER_ID`, when set.
    pub member_id: Option<Uuid>,
    /// `MM_SYMBOLS`.
    pub symbols: Vec<String>,
}

/// The kill switch of the market-maker bot (PAP-12, XAD-22): the file `MM_KILL_FILE` the bot
/// watches. `oxb_app` implements it; the bot and the API share the file.
#[async_trait]
pub trait MmControl: Send + Sync {
    /// The settings and the state of the switch now.
    fn settings(&self) -> MmSettings;

    /// Raises (`true`) or lowers the switch.
    async fn set_killed(&self, killed: bool) -> Result<(), AppError>;
}

/// The switch of a process that has none wired: the bot is off.
struct NoMm;

#[async_trait]
impl MmControl for NoMm {
    fn settings(&self) -> MmSettings {
        MmSettings {
            enabled: false,
            killed: false,
            member_id: None,
            symbols: Vec::new(),
        }
    }

    async fn set_killed(&self, _killed: bool) -> Result<(), AppError> {
        Err(crate::domain::errors::mm_bot_not_configured())
    }
}

/// The engine side of the gateway: the shards and their layout (EXC-23, EXC-28).
pub struct Engine {
    /// The matching shards.
    pub matching: Arc<dyn Matching>,
    /// The public depth of the books (MKD-12, MKD-13).
    pub depth: Arc<dyn Depth>,
    /// `ENGINE_SHARDS`: symbol → shard.
    pub shards: BTreeMap<String, u32>,
    /// `ENGINE_MAX_INFLIGHT`.
    pub max_inflight: usize,
    /// `SPOT_PLACE_TTL_S`: a place command's deadline is the order's creation plus this (SPT-14).
    pub place_ttl: std::time::Duration,
}

/// The use cases of the module on their shared components.
// The fields are read by the use cases the generators add.
#[allow(dead_code)]
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
    funds: Arc<dyn Funds>,
    notify: Arc<dyn Notify>,
    engine: Engine,
    guards: Arc<oxb_kernel_http::Guards>,
    assets: Arc<dyn Assets>,
    audit: Arc<dyn Audit>,
    mm: Arc<dyn MmControl>,
    /// The check of native signed order requests and their rate limits (XAP-4, XAP-7).
    signer: Option<Arc<dyn Signer>>,
    /// Symbols this process has sent `Open` for (SPT-14).
    opened: Mutex<BTreeSet<String>>,
}

impl UseCases {
    /// The database, for the compat queries.
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    /// The clock.
    pub(crate) fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    /// Binds the use cases to their components.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        jobs: Arc<dyn Queue>,
        events: Arc<dyn Publisher>,
        funds: Arc<dyn Funds>,
        notify: Arc<dyn Notify>,
        engine: Engine,
        guards: Arc<oxb_kernel_http::Guards>,
        assets: Arc<dyn Assets>,
        audit: Arc<dyn Audit>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
            funds,
            notify,
            engine,
            guards,
            assets,
            audit,
            mm: Arc::new(NoMm),
            signer: None,
            opened: Mutex::new(BTreeSet::new()),
        }
    }

    /// Wires the kill switch of the market-maker bot (XAD-22).
    #[must_use]
    pub fn with_mm_control(mut self, mm: Arc<dyn MmControl>) -> Self {
        self.mm = mm;
        self
    }

    /// Wires the check of native signed order requests (XAP-4, XAP-7); without it the order
    /// operations accept only a bearer session and count no limit.
    #[must_use]
    pub fn with_signer(mut self, signer: Arc<dyn Signer>) -> Self {
        self.signer = Some(signer);
        self
    }

    /// The signer, when wired.
    pub(crate) fn signer(&self) -> Option<&Arc<dyn Signer>> {
        self.signer.as_ref()
    }

    /// The public market-data feed of each shard of `ENGINE_SHARDS` (MKD-13).
    pub fn feeds(&self) -> Vec<BackgroundTask> {
        let shards: BTreeSet<u32> = self.engine.shards.values().copied().collect();
        self.engine
            .depth
            .feeds(&shards.into_iter().collect::<Vec<_>>())
    }

    /// One projector per shard of `ENGINE_SHARDS` (SPT-13).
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
                    self.notify.clone(),
                    shard,
                )
            })
            .collect()
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl oxb_kernel_http::GuardState for UseCases {
    fn guards(&self) -> &oxb_kernel_http::Guards {
        &self.guards
    }
}
