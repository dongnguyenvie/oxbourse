//! The drivers of the [`Aggregator`]: [`run`] live on the wall clock, [`Replayer`] (and
//! [`replay`], [`replay_feed`]) on the timestamps of recorded ticks (MKD-5).
//!
//! Both step the same 250 ms grid: at each grid time `t` the index of every symbol is computed
//! from the ticks received before it, and a tick is published unless no fresh source is left. A
//! replay of the same ticks therefore yields the same index ticks, ids included (EXC-22).

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use oxb_infra_feeds::{PriceFeed, Tick};
use tokio::sync::{broadcast, mpsc};

use crate::{Aggregator, IndexConfig, IndexLog, IndexMetrics, IndexTick};

/// The first grid time at or after `ms`.
#[must_use]
pub fn grid_ceil(ms: i64, tick_ms: i64) -> i64 {
    let step = tick_ms.max(1);
    ms.div_euclid(step)
        .saturating_add(i64::from(ms.rem_euclid(step) != 0))
        * step
}

/// The last grid time at or before `ms`.
#[must_use]
pub fn grid_floor(ms: i64, tick_ms: i64) -> i64 {
    let step = tick_ms.max(1);
    ms.div_euclid(step) * step
}

/// Wall clock, ms since the Unix epoch.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Where the live service sends what it computes.
pub struct Outputs {
    /// The index log the ticks are appended to (MKD-4).
    pub log: Arc<dyn IndexLog>,
    /// The index series, when the service has a registry.
    pub metrics: Option<IndexMetrics>,
    /// Each published tick, for the `index.<symbol>` public stream (MKD-20); a send without
    /// receivers is not an error.
    pub fanout: Option<broadcast::Sender<IndexTick>>,
}

impl Outputs {
    async fn step(&self, agg: &Aggregator, at_ms: i64) {
        for c in agg.compute_all(at_ms) {
            if let Some(m) = &self.metrics {
                m.record(&c);
            }
            let Some(tick) = c.tick else {
                tracing::debug!(symbol = %c.symbol, at_ms, "index: no fresh source");
                continue;
            };
            if let Err(e) = self.log.append(&tick).await {
                tracing::warn!(symbol = %tick.symbol, at_ms, error = %e, "index: append failed");
                continue;
            }
            if let Some(tx) = &self.fanout {
                let _ = tx.send(tick);
            }
        }
    }
}

/// Runs the index service until `stop` resolves: applies each tick of `ticks` (the merged output
/// of the feed drivers, `oxb_infra_feeds::run`) and, at every grid time of the wall clock,
/// publishes the index of every symbol to `out`. Grid times missed while the process was busy
/// are skipped (the next step is the latest grid time passed). When every feed sender is
/// dropped the grid keeps running, so the index goes `degraded` and then stops as the prices
/// age (MKD-2).
pub async fn run(
    mut ticks: mpsc::Receiver<Tick>,
    cfg: IndexConfig,
    out: Outputs,
    stop: impl Future<Output = ()>,
) {
    let mut agg = Aggregator::new(cfg);
    let mut next = grid_ceil(now_ms().saturating_add(1), cfg.tick_ms);
    let mut open = true;
    tokio::pin!(stop);
    loop {
        let wait = u64::try_from(next.saturating_sub(now_ms())).unwrap_or(0);
        tokio::select! {
            biased;
            () = &mut stop => return,
            t = ticks.recv(), if open => match t {
                Some(t) => {
                    agg.apply(&t);
                }
                None => {
                    tracing::warn!("index: every feed stopped");
                    open = false;
                }
            },
            () = tokio::time::sleep(Duration::from_millis(wait)) => {
                let at = grid_floor(now_ms(), cfg.tick_ms).max(next);
                out.step(&agg, at).await;
                next = at.saturating_add(cfg.tick_ms);
            }
        }
    }
}

/// The deterministic driver: ticks in, index ticks out, time taken from the ticks.
#[derive(Debug, Clone)]
pub struct Replayer {
    agg: Aggregator,
    next: Option<i64>,
    last_ts: i64,
}

impl Replayer {
    /// A replayer with no ticks yet.
    #[must_use]
    pub fn new(cfg: IndexConfig) -> Self {
        Self {
            agg: Aggregator::new(cfg),
            next: None,
            last_ts: i64::MIN,
        }
    }

    /// Feeds one recorded tick: first steps every grid time before its timestamp, then applies
    /// it. Returns the index ticks of those steps.
    pub fn push(&mut self, tick: &Tick, metrics: Option<&IndexMetrics>) -> Vec<IndexTick> {
        let tick_ms = self.agg.config().tick_ms;
        let next = self
            .next
            .get_or_insert_with(|| grid_ceil(tick.ts_ms, tick_ms));
        let mut out = Vec::new();
        while *next < tick.ts_ms {
            step(&self.agg, *next, metrics, &mut out);
            *next = next.saturating_add(tick_ms);
        }
        self.agg.apply(tick);
        self.last_ts = self.last_ts.max(tick.ts_ms);
        out
    }

    /// Steps the grid times up to the last tick's timestamp, after the last tick.
    pub fn finish(&mut self, metrics: Option<&IndexMetrics>) -> Vec<IndexTick> {
        let tick_ms = self.agg.config().tick_ms;
        let mut out = Vec::new();
        if let Some(next) = self.next.as_mut() {
            while *next <= self.last_ts {
                step(&self.agg, *next, metrics, &mut out);
                *next = next.saturating_add(tick_ms);
            }
        }
        out
    }
}

fn step(agg: &Aggregator, at_ms: i64, metrics: Option<&IndexMetrics>, out: &mut Vec<IndexTick>) {
    for c in agg.compute_all(at_ms) {
        if let Some(m) = metrics {
            m.record(&c);
        }
        out.extend(c.tick);
    }
}

/// The index ticks of recorded `ticks`, in grid order then symbol order (MKD-5).
pub fn replay(
    cfg: IndexConfig,
    ticks: impl IntoIterator<Item = Tick>,
    metrics: Option<&IndexMetrics>,
) -> Vec<IndexTick> {
    let mut r = Replayer::new(cfg);
    let mut out: Vec<IndexTick> = ticks
        .into_iter()
        .flat_map(|t| r.push(&t, metrics))
        .collect();
    out.extend(r.finish(metrics));
    out
}

/// [`replay`] over a feed that ends, such as the `replay` driver of `oxb_infra_feeds` at
/// `Pace::Instant`.
///
/// # Errors
/// The feed's connection or protocol failure; a replay is not reconnected.
pub async fn replay_feed<F: PriceFeed>(
    feed: &mut F,
    cfg: IndexConfig,
    metrics: Option<&IndexMetrics>,
) -> oxb_infra_feeds::Result<Vec<IndexTick>> {
    feed.connect().await?;
    let mut r = Replayer::new(cfg);
    let mut out = Vec::new();
    while let Some(t) = feed.next_tick().await? {
        out.extend(r.push(&t, metrics));
    }
    out.extend(r.finish(metrics));
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-4.9: replaying the same file twice gives the same index ticks"]
    fn replay_is_deterministic() {}
}
