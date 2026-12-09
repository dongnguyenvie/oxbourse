//! The use cases of the spot module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx. The gateway (SPT-3, SPT-11, XAP-5) is in `gateway`, the projection of the engine
//! events (SPT-13) in [`projector`].

mod cancel_all_spot_orders;
mod cancel_spot_order;
mod gateway;
mod get_spot_depth;
mod get_spot_order;
mod list_spot_markets;
mod list_spot_my_trades;
mod list_spot_open_orders;
mod list_spot_order_history;
mod place_spot_order;
pub mod projector;
mod view;

pub use cancel_all_spot_orders::{CancelAllSpotOrders, CancelAllSpotOrdersInput};
pub use cancel_spot_order::CancelSpotOrder;
pub use get_spot_order::GetSpotOrder;
pub use list_spot_markets::ListSpotMarkets;
pub use list_spot_my_trades::ListSpotMyTrades;
pub use list_spot_open_orders::ListSpotOpenOrders;
pub use list_spot_order_history::ListSpotOrderHistory;
pub use place_spot_order::{PlaceSpotOrder, PlaceSpotOrderInput};
pub use projector::Projector;
pub use view::{SpotOrder, SpotTrade};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
pub use get_spot_depth::GetSpotDepth;
use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use oxb_kernel_platform::BackgroundTask;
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

/// The spot matching shards (SPT-14, SPT-23, SPT-26): commands appended to `cmd.spot.<shard>`
/// and the event records of `evt.spot.<shard>`, in the module's types. `oxb_app` implements it
/// over the event log and `oxb_engine_matching` (ENG-581, ENG-583). Failures of the log are
/// 503 `ENGINE_UNAVAILABLE`.
#[async_trait]
pub trait Matching: Send + Sync {
    /// Commands appended to `shard` and not yet answered (EXC-28).
    async fn backlog(&self, shard: u32) -> Result<u64, AppError>;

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
    engine: Engine,
    guards: Arc<oxb_kernel_http::Guards>,
    /// Symbols this process has sent `Open` for (SPT-14).
    opened: Mutex<BTreeSet<String>>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        jobs: Arc<dyn Queue>,
        events: Arc<dyn Publisher>,
        funds: Arc<dyn Funds>,
        engine: Engine,
        guards: Arc<oxb_kernel_http::Guards>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
            funds,
            engine,
            guards,
            opened: Mutex::new(BTreeSet::new()),
        }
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
