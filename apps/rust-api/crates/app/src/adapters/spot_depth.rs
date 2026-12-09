//! `oxb_mod_spot` reads the public depth of its books (MKD-12, MKD-13) from the market-data feed
//! of `oxb_app::marketdata` (ENG-581, ENG-583): one feed per shard builds the views from the event
//! records, and a snapshot is read from them. The same feed folds the fills into the spot market
//! candles (MKD-29), reading the units of a market from the spot module's market table.

use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use oxb_engine_matching::Symbol;
use oxb_infra_eventlog::EventLog;
use oxb_infra_realtime::StreamSender;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;
use oxb_kernel_platform::{BackgroundTask, Deps};
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_spot::app::{Depth, GetSpotDepth};
use rust_decimal::Decimal;

use crate::marketdata::{CandleFold, MarketBoard, Sinks, Units, UnitsSource, run_feed};
use crate::matching::SPOT_ENGINE;

/// Wait before a feed that stopped starts again from the first record.
const RESTART_AFTER: Duration = Duration::from_secs(5);

/// The market-data feed as the spot module's [`Depth`].
pub struct SpotDepth {
    log: Arc<dyn EventLog>,
    hub: Arc<dyn StreamSender>,
    candles: Arc<CandleFold>,
    /// The board of each shard; a restarted feed rebuilds its board and swaps it in.
    boards: Arc<Mutex<BTreeMap<u32, MarketBoard>>>,
}

impl SpotDepth {
    /// The feed on the process's event log and realtime hub.
    pub fn new(deps: &Deps) -> Self {
        Self {
            log: Arc::clone(&deps.eventlog),
            hub: deps.hub.clone(),
            candles: Arc::new(CandleFold::new(
                MarketdataModule::new(deps).writer(),
                Arc::new(SpotUnits {
                    db: deps.db.clone(),
                }),
                deps.hub.clone(),
            )),
            boards: Arc::default(),
        }
    }
}

/// The units of a spot market, from its row.
struct SpotUnits {
    db: Db,
}

#[async_trait]
impl UnitsSource for SpotUnits {
    async fn units(&self, symbol: &str) -> Result<Option<Units>, String> {
        let Some(row) = oxb_mod_spot::infra::market(self.db.conn(), symbol)
            .await
            .map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        let parse = |s: &str| Decimal::from_str(s).map_err(|e| format!("spot_markets: {e}"));
        Ok(Some(Units {
            tick_size: parse(&row.tick_size)?,
            step_size: parse(&row.step_size)?,
        }))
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
                    Sinks {
                        hub: Arc::clone(&self.hub),
                        candles: Some(Arc::clone(&self.candles)),
                    },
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
    sinks: Sinks,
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
            sinks.clone(),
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
