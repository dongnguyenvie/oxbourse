//! The engine of the `marketdata` service (EXC-20, MKD-1..5, MKD-10, MKD-20): the public trade
//! feeds of `INDEX_FEEDS` (one task each, reconnecting with backoff, `oxb_infra_feeds::run`) send
//! their ticks into one channel; the index service (`oxb_infra_index::service::run`) computes the
//! index of `INDEX_SYMBOLS` on the 250 ms grid and appends each tick to the index log on the
//! process's event log ([`Deps::eventlog`], read back by binary rounds, BIN-20), records the index
//! metrics, and fans each tick out to the candle writer of `oxb_mod_marketdata` (MKD-10) and the
//! public streams `index.<symbol>` and `candles.<symbol>.<interval>` (MKD-25).

use std::sync::Arc;
use std::time::Duration;

use oxb_infra_feeds::Tick;
use oxb_infra_index::eventlog::EventLogIndex;
use oxb_infra_index::service::{Outputs, run as run_index};
use oxb_infra_index::{INDEX_TICK_MS, IndexConfig, IndexLog, IndexMetrics, IndexTick};
use oxb_infra_realtime::StreamSender;
use oxb_kernel_config::MarketFeed;
use oxb_kernel_platform::Deps;
use oxb_mod_marketdata::{IndexSample, MarketdataModule, UseCases as CandleWriter};
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinSet;

use crate::AppRunError;

/// Ticks waiting between the feeds and the index.
const FEED_BUFFER: usize = 4_096;
/// Index ticks waiting for the candle writer and the stream; a slower consumer skips the oldest.
const FANOUT_BUFFER: usize = 1_024;
/// How long the fan-out may take to finish its last ticks after the stop.
const FANOUT_GRACE: Duration = Duration::from_secs(2);

/// Runs the feeds and the index until `stop` resolves.
pub(crate) async fn run(
    deps: Deps,
    metrics: oxb_infra_observability::Metrics,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    let market = deps.config.market.clone();
    let cfg = IndexConfig {
        stale_ms: market.index_stale_ms,
        outlier_bps: market.index_outlier_bps,
        tick_ms: INDEX_TICK_MS,
    };
    let log: Arc<dyn IndexLog> = Arc::new(EventLogIndex::new(deps.eventlog.clone()));
    let index_metrics = IndexMetrics::new(metrics.registry())
        .map_err(|e| AppRunError::component("marketdata metrics", e))?;

    let (tick_tx, tick_rx) = mpsc::channel::<Tick>(FEED_BUFFER);
    let symbols: Vec<&str> = market.index_symbols.iter().map(String::as_str).collect();
    let mut feeds = JoinSet::new();
    let feed_names: Vec<String> = match market.feed {
        MarketFeed::Replay => {
            crate::marketdata::spawn_replay(&market, tick_tx.clone(), &mut feeds)
                .map_err(|e| AppRunError::component("marketdata", e))?;
            vec!["replay".to_owned()]
        }
        MarketFeed::Live => {
            let names: Vec<String> = if market.index_feeds.is_empty() {
                oxb_infra_feeds::names()
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            } else {
                market.index_feeds.clone()
            };
            for name in &names {
                if !oxb_infra_feeds::spawn(name, &symbols, tick_tx.clone(), &mut feeds) {
                    return Err(AppRunError::component(
                        "marketdata",
                        format!(
                            "INDEX_FEEDS: {name} is not one of {}",
                            oxb_infra_feeds::names().join(", ")
                        ),
                    ));
                }
            }
            names
        }
    };
    // The index sees its input end once every feed task ends.
    drop(tick_tx);
    tracing::info!(
        feeds = ?feed_names,
        symbols = ?market.index_symbols,
        "marketdata: index running"
    );

    let (fan_tx, fan_rx) = broadcast::channel::<IndexTick>(FANOUT_BUFFER);
    let writer = MarketdataModule::new(&deps).writer();
    let streams: Arc<dyn StreamSender> = deps.hub.clone();
    let fanout = tokio::spawn(fan_out(fan_rx, writer, streams));

    run_index(
        tick_rx,
        cfg,
        Outputs {
            log,
            metrics: Some(index_metrics),
            fanout: Some(fan_tx),
        },
        stop,
    )
    .await;

    feeds.abort_all();
    while feeds.join_next().await.is_some() {}
    // `run_index` dropped the broadcast sender: the fan-out drains and ends.
    if tokio::time::timeout(FANOUT_GRACE, fanout).await.is_err() {
        tracing::warn!("marketdata: fan-out cut at the shutdown grace");
    }
    Ok(())
}

/// Folds each index tick into the index candles of its symbol and sends it on `index.<symbol>`.
async fn fan_out(
    mut ticks: broadcast::Receiver<IndexTick>,
    writer: Arc<CandleWriter>,
    streams: Arc<dyn StreamSender>,
) {
    loop {
        let tick = match ticks.recv().await {
            Ok(t) => t,
            Err(broadcast::error::RecvError::Lagged(n)) => {
                tracing::warn!(skipped = n, "marketdata: fan-out behind, ticks skipped");
                continue;
            }
            Err(broadcast::error::RecvError::Closed) => return,
        };
        let price = tick.price.to_string();
        match writer
            .record_index_tick(&IndexSample {
                symbol: &tick.symbol,
                at_ms: tick.at_ms,
                price: &price,
            })
            .await
        {
            Ok(candles) => {
                // MKD-25: the candle being built, as an item of the REST `candles` answer.
                for (interval, c) in candles {
                    let frame = serde_json::json!({
                        "time": c.time, "open": c.open, "high": c.high,
                        "low": c.low, "close": c.close, "volume": c.volume,
                    });
                    let stream = format!("candles.{}.{}", tick.symbol, interval.as_str());
                    if let Err(e) = streams.send_to_stream(&stream, &frame).await {
                        tracing::debug!(%stream, error = %e, "marketdata: candle frame not sent");
                    }
                }
            }
            Err(e) => {
                tracing::warn!(symbol = %tick.symbol, error = %e, "marketdata: index candle not folded");
            }
        }
        let data = serde_json::json!({
            "symbol": tick.symbol,
            "price": price,
            "degraded": tick.degraded,
            "atMs": tick.at_ms,
        });
        if let Err(e) = streams
            .send_to_stream(&format!("index.{}", tick.symbol), &data)
            .await
        {
            tracing::debug!(symbol = %tick.symbol, error = %e, "marketdata: index frame not sent");
        }
    }
}
