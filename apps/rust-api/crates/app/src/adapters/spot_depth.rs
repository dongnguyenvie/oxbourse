//! `oxb_mod_spot` reads the public depth of its books (MKD-12, MKD-13) from the market-data feed
//! of `oxb_app::marketdata` (ENG-581, ENG-583): one feed per shard builds the views from the event
//! records, and a snapshot is read from them.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use oxb_engine_matching::Symbol;
use oxb_infra_eventlog::EventLog;
use oxb_infra_realtime::StreamSender;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::{BackgroundTask, Deps};
use oxb_mod_spot::app::{Depth, GetSpotDepth};

use crate::marketdata::{MarketBoard, run_feed};
use crate::matching::SPOT_ENGINE;

/// Wait before a feed that stopped starts again from the first record.
const RESTART_AFTER: Duration = Duration::from_secs(5);

/// The market-data feed as the spot module's [`Depth`].
pub struct SpotDepth {
    log: Arc<dyn EventLog>,
    hub: Arc<dyn StreamSender>,
    /// The board of each shard; a restarted feed rebuilds its board and swaps it in.
    boards: Arc<Mutex<BTreeMap<u32, MarketBoard>>>,
}

impl SpotDepth {
    /// The feed on the process's event log and realtime hub.
    pub fn new(deps: &Deps) -> Self {
        Self {
            log: Arc::clone(&deps.eventlog),
            hub: deps.hub.clone(),
            boards: Arc::default(),
        }
    }
}

#[async_trait]
impl Depth for SpotDepth {
    async fn snapshot(&self, symbol: &str) -> Result<Option<GetSpotDepth>, AppError> {
        let symbol = Symbol::new(symbol).map_err(AppError::internal)?;
        let boards = self.boards.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(boards
            .values()
            .find_map(|b| b.depth_snapshot(&symbol))
            .map(|s| GetSpotDepth {
                last_update_id: s.last_update_id,
                bids: s.bids,
                asks: s.asks,
            }))
    }

    fn feeds(&self, shards: &[u32]) -> Vec<BackgroundTask> {
        shards
            .iter()
            .map(|&shard| {
                Box::pin(keep_feeding(
                    Arc::clone(&self.log),
                    Arc::clone(&self.hub),
                    Arc::clone(&self.boards),
                    shard,
                )) as BackgroundTask
            })
            .collect()
    }
}

/// Runs the feed of `shard`, again from the first record whenever it stops.
async fn keep_feeding(
    log: Arc<dyn EventLog>,
    hub: Arc<dyn StreamSender>,
    boards: Arc<Mutex<BTreeMap<u32, MarketBoard>>>,
    shard: u32,
) {
    loop {
        let board = MarketBoard::new();
        boards
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(shard, board.clone());
        let ended = run_feed(
            Arc::clone(&log),
            Arc::clone(&hub),
            board,
            SPOT_ENGINE,
            shard,
            1,
            std::future::pending(),
        )
        .await;
        if let Err(e) = ended {
            tracing::error!(shard, error = %e, "spot market-data feed stopped; restarting");
        }
        tokio::time::sleep(RESTART_AFTER).await;
    }
}
