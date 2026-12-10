//! The public books of the process (MKD-12, MKD-13, MKD-20, FUT-20): one feed per shard of each
//! engine (`spot`, `perp`) builds the views from `evt.<engine>.<shard>` and publishes the frames;
//! the depth snapshot is read from the views. The spot feed also folds the fills into the spot
//! market candles (MKD-30) when the module was given the units of a market.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use oxb_engine_matching::Symbol;
use oxb_infra_eventlog::EventLog;
use oxb_infra_realtime::StreamSender;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::{BackgroundTask, Deps};
use oxb_mod_marketdata_port::{Book, DepthReader, DepthSnapshot};

use super::UseCases;
use super::candle_fold::{CandleFold, UnitsSource};
use super::feed::{MarketBoard, Sinks, follow_board, run_feed};
use super::view::PublicTrade;

/// The engine name of the spot event subjects (`evt.spot.<shard>`).
const SPOT_ENGINE: &str = "spot";
/// The engine name of the perp event subjects (`evt.perp.<shard>`).
const PERP_ENGINE: &str = "perp";

/// Wait before a feed that stopped starts again from the first record.
const RESTART_AFTER: Duration = Duration::from_secs(5);

type Boards = Arc<Mutex<BTreeMap<u32, MarketBoard>>>;

/// The feeds and views of the shards of `ENGINE_SHARDS`.
pub struct Books {
    log: Arc<dyn EventLog>,
    hub: Arc<dyn StreamSender>,
    shards: BTreeSet<u32>,
    candles: Option<Arc<CandleFold>>,
    spot: Boards,
    perp: Boards,
}

impl Books {
    /// The feeds on the process's event log and realtime hub; with `units`, the spot feed folds
    /// the fills into candles written through `writer` (MKD-30).
    pub fn new(deps: &Deps, writer: Arc<UseCases>, units: Option<Arc<dyn UnitsSource>>) -> Self {
        let candles = units.map(|units| Arc::new(CandleFold::new(writer, units, deps.hub.clone())));
        Self {
            log: Arc::clone(&deps.eventlog),
            hub: deps.hub.clone(),
            shards: deps.config.engine.shards.values().copied().collect(),
            candles,
            spot: Boards::default(),
            perp: Boards::default(),
        }
    }

    /// One feed per shard of `ENGINE_SHARDS` and engine: it reads the event records from the
    /// first one and publishes `depth.<symbol>`, `trades.<symbol>` and `ticker.<symbol>`
    /// (MKD-20), starting again after [`RESTART_AFTER`] when it stops.
    pub fn feeds(&self) -> Vec<BackgroundTask> {
        let mut tasks: Vec<BackgroundTask> = Vec::new();
        for &shard in &self.shards {
            for (engine, boards, candles) in [
                (SPOT_ENGINE, &self.spot, self.candles.clone()),
                (PERP_ENGINE, &self.perp, None),
            ] {
                tasks.push(Box::pin(keep_feeding(
                    Arc::clone(&self.log),
                    Sinks {
                        hub: Arc::clone(&self.hub),
                        candles,
                    },
                    Arc::clone(boards),
                    engine,
                    shard,
                )));
            }
        }
        tasks
    }

    /// The feeds of [`Books::feeds`] that only keep the views: no frame, no candle. For an `api`
    /// process whose workers run elsewhere (`DEPLOY_MODE=cluster`).
    pub fn view_feeds(&self) -> Vec<BackgroundTask> {
        let mut tasks: Vec<BackgroundTask> = Vec::new();
        for &shard in &self.shards {
            for (engine, boards) in [(SPOT_ENGINE, &self.spot), (PERP_ENGINE, &self.perp)] {
                tasks.push(Box::pin(keep_following(
                    Arc::clone(&self.log),
                    Arc::clone(boards),
                    engine,
                    shard,
                )));
            }
        }
        tasks
    }

    /// The recent trades of a spot or perp symbol, oldest first (MKD-31); empty while no feed
    /// has seen the symbol. Spot and perp symbols never share a name, so one read serves both.
    #[must_use]
    pub fn recent_trades(&self, symbol: &Symbol) -> Vec<PublicTrade> {
        [&self.spot, &self.perp]
            .into_iter()
            .find_map(|boards| {
                let boards = boards.lock().unwrap_or_else(PoisonError::into_inner);
                boards.values().find_map(|b| b.recent_trades(symbol))
            })
            .unwrap_or_default()
    }
}

impl DepthReader for Books {
    fn depth(&self, book: Book, symbol: &str) -> Result<Option<DepthSnapshot>, AppError> {
        let symbol = Symbol::new(symbol).map_err(AppError::internal)?;
        let boards = match book {
            Book::Spot => &self.spot,
            Book::Perp => &self.perp,
        };
        let boards = boards.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(boards
            .values()
            .find_map(|b| b.depth_snapshot(&symbol))
            .map(|s| DepthSnapshot {
                last_update_id: s.last_update_id,
                bids: s.bids,
                asks: s.asks,
            }))
    }
}

/// Follows `shard` into its view, again from the first record whenever it stops.
async fn keep_following(log: Arc<dyn EventLog>, boards: Boards, engine: &'static str, shard: u32) {
    loop {
        let board = fresh_board(&boards, shard);
        let ended = follow_board(
            Arc::clone(&log),
            board,
            engine,
            shard,
            1,
            std::future::pending(),
        )
        .await;
        if let Err(e) = ended {
            tracing::error!(engine, shard, error = %e, "market-data: view stopped; restarting");
        }
        tokio::time::sleep(RESTART_AFTER).await;
    }
}

/// An empty board for `shard`, in place of the one it had.
fn fresh_board(boards: &Boards, shard: u32) -> MarketBoard {
    let board = MarketBoard::new();
    boards
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(shard, board.clone());
    board
}

/// Runs the feed of `shard`, again from the first record whenever it stops.
async fn keep_feeding(
    log: Arc<dyn EventLog>,
    sinks: Sinks,
    boards: Boards,
    engine: &'static str,
    shard: u32,
) {
    loop {
        let board = fresh_board(&boards, shard);
        let ended = run_feed(
            Arc::clone(&log),
            sinks.clone(),
            board,
            engine,
            shard,
            1,
            std::future::pending(),
        )
        .await;
        if let Err(e) = ended {
            tracing::error!(engine, shard, error = %e, "market-data: feed stopped; restarting");
        }
        tokio::time::sleep(RESTART_AFTER).await;
    }
}
