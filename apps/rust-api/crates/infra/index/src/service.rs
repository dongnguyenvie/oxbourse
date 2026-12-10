//! The drivers of the [`Aggregator`]: [`run`] live on the wall clock, [`Replayer`] (and
//! [`replay`], [`replay_feed`]) on the timestamps of recorded ticks (MKD-5).
//!
//! Both step the same 250 ms grid: at each grid time `t` the index of every symbol is computed
//! from the ticks received before it and passed through its [`Breaker`] (MKD-14), and a tick is
//! published unless no used source is left or the breaker is frozen; a trip or a reset is appended
//! as a [`BreakerEvent`]. A replay of the same ticks therefore yields the same index ticks and
//! breaker events, ids included (EXC-22).

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use oxb_infra_feeds::{PriceFeed, Tick};
use tokio::sync::{broadcast, mpsc};

use crate::{
    Aggregator, Breaker, BreakerAction, BreakerEvent, IndexConfig, IndexLog, IndexMetrics,
    IndexRecord, IndexTick,
};

/// The latest feed timestamp accepted, ms since the Unix epoch (the end of year 9999). A tick
/// outside `0..=MAX_TS_MS` is dropped, so stepping the grid to it is bounded (MKD-27).
pub const MAX_TS_MS: i64 = 253_402_300_799_999;

/// Whether a feed timestamp is inside the accepted range (MKD-27).
#[must_use]
pub fn ts_in_range(ts_ms: i64) -> bool {
    (0..=MAX_TS_MS).contains(&ts_ms)
}

/// The first grid time at or after `ms`; where that would pass `i64::MAX` it is the last grid
/// time at or before it, never a panic or a wrap (MKD-27).
#[must_use]
pub fn grid_ceil(ms: i64, tick_ms: i64) -> i64 {
    let step = tick_ms.max(1);
    let floor = grid_floor(ms, step);
    if floor == ms {
        return floor;
    }
    floor.checked_add(step).unwrap_or(floor)
}

/// The last grid time at or before `ms`.
#[must_use]
pub fn grid_floor(ms: i64, tick_ms: i64) -> i64 {
    let step = tick_ms.max(1);
    ms.div_euclid(step).saturating_mul(step)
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

/// Logs a breaker trip (the staff alert next to `oxb_index_frozen`, MKD-14) or reset.
fn log_breaker(ev: &BreakerEvent) {
    match ev.breaker {
        BreakerAction::Tripped => tracing::error!(
            symbol = %ev.symbol,
            at_ms = ev.at_ms,
            reason = ev.reason.as_str(),
            "index: circuit breaker tripped, index frozen"
        ),
        BreakerAction::Reset => tracing::warn!(
            symbol = %ev.symbol,
            at_ms = ev.at_ms,
            reason = ev.reason.as_str(),
            "index: circuit breaker reset, index resumed"
        ),
    }
}

impl Outputs {
    async fn step(&self, agg: &Aggregator, breaker: &mut Breaker, at_ms: i64) {
        for c in agg.compute_all(at_ms) {
            let outliers = c.outliers.clone();
            let symbol = c.symbol.clone();
            let b = breaker.step(agg.config(), c);
            if let Some(m) = &self.metrics {
                m.record(&symbol, &outliers, &b);
            }
            if let Some(ev) = &b.event {
                log_breaker(ev);
                if let Err(e) = self.log.append_breaker(ev).await {
                    tracing::warn!(symbol = %ev.symbol, at_ms, error = %e, "index: breaker append failed");
                }
            }
            let Some(tick) = b.tick else {
                tracing::debug!(symbol = %symbol, at_ms, frozen = b.frozen, "index: no tick");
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
    let tick_ms = cfg.tick_ms;
    let max_skew_ms = cfg.max_skew_ms;
    let mut agg = Aggregator::new(cfg);
    let mut breaker = Breaker::new();
    let mut next = grid_ceil(now_ms().saturating_add(1), tick_ms);
    let mut open = true;
    tokio::pin!(stop);
    loop {
        let wait = u64::try_from(next.saturating_sub(now_ms())).unwrap_or(0);
        // `biased`, the grid before the ticks: a source that is always ready (a replay at speed 0,
        // looped) must not keep the grid from publishing, and the stop is looked at first.
        tokio::select! {
            biased;
            () = &mut stop => return,
            () = tokio::time::sleep(Duration::from_millis(wait)) => {
                let at = grid_floor(now_ms(), tick_ms).max(next);
                out.step(&agg, &mut breaker, at).await;
                next = at.saturating_add(tick_ms);
            }
            t = ticks.recv(), if open => match t {
                Some(t) => {
                    let ahead_ms = t.ts_ms.saturating_sub(now_ms());
                    if !ts_in_range(t.ts_ms) {
                        tracing::warn!(source = %t.source, ts_ms = t.ts_ms, "index: tick timestamp out of range, dropped");
                    } else if ahead_ms > max_skew_ms {
                        // Held, it would stay fresh and shut out every real tick (MKD-5).
                        tracing::warn!(source = %t.source, symbol = %t.symbol, ahead_ms, "index: tick ahead of the clock, dropped");
                    } else {
                        agg.apply(&t);
                    }
                }
                None => {
                    tracing::warn!("index: every feed stopped");
                    open = false;
                }
            },
        }
    }
}

/// The deterministic driver: ticks in, index ticks and breaker events out, time taken from the
/// ticks.
#[derive(Debug, Clone)]
pub struct Replayer {
    agg: Aggregator,
    breaker: Breaker,
    next: Option<i64>,
    last_ts: i64,
}

impl Replayer {
    /// A replayer with no ticks yet.
    #[must_use]
    pub fn new(cfg: IndexConfig) -> Self {
        Self {
            agg: Aggregator::new(cfg),
            breaker: Breaker::new(),
            next: None,
            last_ts: i64::MIN,
        }
    }

    /// Feeds one recorded tick: first steps every grid time before its timestamp, then applies
    /// it. Returns the index ticks of those steps.
    pub fn push(&mut self, tick: &Tick, metrics: Option<&IndexMetrics>) -> Vec<IndexTick> {
        ticks_only(self.push_records(tick, metrics))
    }

    /// [`Replayer::push`] with the breaker events of those steps, in step order.
    pub fn push_records(
        &mut self,
        tick: &Tick,
        metrics: Option<&IndexMetrics>,
    ) -> Vec<IndexRecord> {
        if !ts_in_range(tick.ts_ms) {
            return Vec::new();
        }
        let tick_ms = self.agg.config().tick_ms;
        let mut next = *self
            .next
            .get_or_insert_with(|| grid_ceil(tick.ts_ms, tick_ms));
        let mut out = Vec::new();
        while next < tick.ts_ms {
            step(&self.agg, &mut self.breaker, next, metrics, &mut out);
            next = next.saturating_add(tick_ms);
        }
        self.next = Some(next);
        self.agg.apply(tick);
        self.last_ts = self.last_ts.max(tick.ts_ms);
        out
    }

    /// Steps the grid times up to the last tick's timestamp, after the last tick.
    pub fn finish(&mut self, metrics: Option<&IndexMetrics>) -> Vec<IndexTick> {
        ticks_only(self.finish_records(metrics))
    }

    /// [`Replayer::finish`] with the breaker events of those steps.
    pub fn finish_records(&mut self, metrics: Option<&IndexMetrics>) -> Vec<IndexRecord> {
        let tick_ms = self.agg.config().tick_ms;
        let mut out = Vec::new();
        if let Some(mut next) = self.next {
            while next <= self.last_ts {
                step(&self.agg, &mut self.breaker, next, metrics, &mut out);
                next = next.saturating_add(tick_ms);
            }
            self.next = Some(next);
        }
        out
    }
}

fn ticks_only(records: Vec<IndexRecord>) -> Vec<IndexTick> {
    records
        .into_iter()
        .filter_map(|r| match r {
            IndexRecord::Tick(t) => Some(t),
            IndexRecord::Breaker(_) => None,
        })
        .collect()
}

fn step(
    agg: &Aggregator,
    breaker: &mut Breaker,
    at_ms: i64,
    metrics: Option<&IndexMetrics>,
    out: &mut Vec<IndexRecord>,
) {
    for c in agg.compute_all(at_ms) {
        let outliers = c.outliers.clone();
        let symbol = c.symbol.clone();
        let b = breaker.step(agg.config(), c);
        if let Some(m) = metrics {
            m.record(&symbol, &outliers, &b);
        }
        out.extend(b.event.map(IndexRecord::Breaker));
        out.extend(b.tick.map(IndexRecord::Tick));
    }
}

/// The index ticks of recorded `ticks`, in grid order then symbol order (MKD-5).
pub fn replay(
    cfg: IndexConfig,
    ticks: impl IntoIterator<Item = Tick>,
    metrics: Option<&IndexMetrics>,
) -> Vec<IndexTick> {
    ticks_only(replay_records(cfg, ticks, metrics))
}

/// [`replay`] with the breaker events, each before the tick of its step (MKD-14): the records the
/// live service appends to the index log for the same input.
pub fn replay_records(
    cfg: IndexConfig,
    ticks: impl IntoIterator<Item = Tick>,
    metrics: Option<&IndexMetrics>,
) -> Vec<IndexRecord> {
    let mut r = Replayer::new(cfg);
    let mut out: Vec<IndexRecord> = ticks
        .into_iter()
        .flat_map(|t| r.push_records(&t, metrics))
        .collect();
    out.extend(r.finish_records(metrics));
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
    use std::str::FromStr;

    use oxb_infra_eventlog::memory::MemoryEventLog;
    use oxb_infra_feeds::replay::{Pace, ReplayFeed};
    use rust_decimal::Decimal;

    use super::*;
    use crate::eventlog::EventLogIndex;
    use crate::{INDEX_STALE_MS, SourceStatus};

    const FIXTURE: &str = include_str!("../../feeds/fixtures/btcusdt.jsonl");

    fn fixture_ticks() -> Vec<Tick> {
        FIXTURE
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// A seeded stream of ticks from four sources over three symbols, with jitter, gaps, one
    /// source that goes silent, one that is sometimes far off, and a late (older) tick now and
    /// then. xorshift: fixed seed, fixed stream.
    fn synthetic(n: usize, seed: u64) -> Vec<Tick> {
        synthetic_with(n, seed, true)
    }

    fn synthetic_with(n: usize, seed: u64, with_late: bool) -> Vec<Tick> {
        let mut x = seed | 1;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let sources = ["alpha", "beta", "gamma", "delta"];
        let symbols = [
            ("BTCUSDT", 6_400_000i64),
            ("ETHUSDT", 320_000),
            ("SOLUSDT", 15_000),
        ];
        let mut ts = 1_700_000_000_000i64;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            ts += i64::try_from(next() % 120).unwrap();
            let (symbol, base) = symbols[usize::try_from(next() % 3).unwrap()];
            let si = usize::try_from(next() % 4).unwrap();
            if si == 3 && (i / 500) % 2 == 1 {
                continue; // `delta` is silent in every other block of 500
            }
            let drift = i64::try_from(next() % 200).unwrap() - 100;
            let mut cents = base + drift * base / 100_000;
            if si == 2 && next() % 50 == 0 {
                cents = cents * 105 / 100; // a 5 % spike on `gamma`
            }
            let late = if next() % 40 == 0 && with_late {
                400
            } else {
                0
            };
            out.push(Tick {
                source: sources[si].to_owned(),
                symbol: symbol.to_owned(),
                price: Decimal::new(cents, 2),
                ts_ms: ts - late,
            });
        }
        out
    }

    fn json(ticks: &[IndexTick]) -> String {
        ticks
            .iter()
            .map(|t| serde_json::to_string(t).unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// OXB-14.31: ticks that are always ready (a replay at `MARKET_REPLAY_SPEED=0`, looped) must not
    /// keep the grid from publishing: the index still steps and sends its ticks.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_flood_of_ready_ticks_does_not_starve_the_grid() {
        let (tx, rx) = mpsc::channel::<Tick>(1_024);
        let (fan_tx, mut fan_rx) = broadcast::channel(64);
        let log: Arc<dyn IndexLog> = Arc::new(EventLogIndex::new(Arc::new(MemoryEventLog::new())));
        let index = tokio::spawn(run(
            rx,
            IndexConfig::default(),
            Outputs {
                log,
                metrics: None,
                fanout: Some(fan_tx),
            },
            std::future::pending(),
        ));
        let flood = tokio::spawn(async move {
            loop {
                let tick = Tick {
                    source: "alpha".into(),
                    symbol: "BTCUSDT".into(),
                    price: Decimal::new(6_400_000, 2),
                    ts_ms: now_ms(),
                };
                if tx.send(tick).await.is_err() {
                    return;
                }
            }
        });
        let first = tokio::time::timeout(Duration::from_secs(3), fan_rx.recv())
            .await
            .expect("the grid publishes within 3 s under a flood of ready ticks")
            .unwrap();
        assert_eq!(first.symbol, "BTCUSDT");
        flood.abort();
        index.abort();
    }

    /// MKD-5: a tick stamped far ahead of the clock is dropped, so it neither prices the index
    /// nor shuts out the real ticks of its source.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_future_dated_tick_does_not_pin_its_source() {
        let (tx, rx) = mpsc::channel::<Tick>(16);
        let (fan_tx, mut fan_rx) = broadcast::channel(64);
        let log: Arc<dyn IndexLog> = Arc::new(EventLogIndex::new(Arc::new(MemoryEventLog::new())));
        let tick = |price: i64, ts_ms: i64| Tick {
            source: "alpha".into(),
            symbol: "BTCUSDT".into(),
            price: Decimal::from(price),
            ts_ms,
        };
        // Both are queued before the service starts, so the first step sees them.
        tx.send(tick(1_000, now_ms() + 3_600_000)).await.unwrap();
        tx.send(tick(100, now_ms())).await.unwrap();
        let index = tokio::spawn(run(
            rx,
            IndexConfig::default(),
            Outputs {
                log,
                metrics: None,
                fanout: Some(fan_tx),
            },
            std::future::pending(),
        ));
        let first = tokio::time::timeout(Duration::from_secs(3), fan_rx.recv())
            .await
            .expect("the real tick is published")
            .unwrap();
        assert_eq!(first.price, Decimal::from(100));
        index.abort();
    }

    #[test]
    fn grid_ceil_does_not_overflow() {
        assert_eq!(grid_ceil(i64::MAX, 250) % 250, 0);
    }

    #[test]
    fn grid_extremes_are_defined() {
        assert_eq!(grid_floor(i64::MIN, 250), i64::MIN, "saturates");
        assert_eq!(grid_ceil(i64::MIN, 250), i64::MIN);
        assert!(!ts_in_range(i64::MAX));
        assert!(!ts_in_range(-1));
        assert!(ts_in_range(MAX_TS_MS));
    }

    #[test]
    fn grid_helpers() {
        assert_eq!(grid_ceil(1000, 250), 1000);
        assert_eq!(grid_ceil(1001, 250), 1250);
        assert_eq!(grid_ceil(-1, 250), 0);
        assert_eq!(grid_floor(1249, 250), 1000);
        assert_eq!(grid_floor(-1, 250), -250);
        assert_eq!(grid_ceil(5, 0), 5, "a zero step is one");
    }

    #[test]
    fn replay_fixture_is_exact() {
        let out = replay(IndexConfig::default(), fixture_ticks(), None);
        // 1000: only `alpha` has spoken (degraded). 1250: the three latest prices; the ticks of
        // 1270 and 1290 are after the step and wait for a grid time that never comes.
        assert_eq!(out.len(), 2, "{out:?}");
        assert_eq!(out[0].id, "index.BTCUSDT.1000");
        assert_eq!(out[0].price, Decimal::from_str("64000.1").unwrap());
        assert!(out[0].degraded);
        assert_eq!(out[1].id, "index.BTCUSDT.1250");
        assert_eq!(out[1].price, Decimal::from_str("64001.5").unwrap());
        assert!(!out[1].degraded);
        assert_eq!(out[1].sources.len(), 3);
    }

    #[test]
    fn replay_is_deterministic() {
        let ticks = synthetic(6000, 0x00C0_FFEE);
        let first = replay(IndexConfig::default(), ticks.clone(), None);
        assert!(
            first.len() > 1000,
            "enough ticks to mean something: {}",
            first.len()
        );
        for _ in 0..3 {
            assert_eq!(
                json(&replay(IndexConfig::default(), ticks.clone(), None)),
                json(&first)
            );
        }
        // A different seed is a different stream, so the equality above is not vacuous.
        let other = replay(IndexConfig::default(), synthetic(6000, 7), None);
        assert_ne!(json(&other), json(&first));
    }

    #[test]
    fn replay_output_is_grid_ordered_with_unique_ids() {
        let out = replay(IndexConfig::default(), synthetic(4000, 42), None);
        let mut seen = std::collections::BTreeSet::new();
        let mut last: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
        for t in &out {
            assert_eq!(t.at_ms % 250, 0, "{}", t.id);
            assert_eq!(t.id, IndexTick::event_id(&t.symbol, t.at_ms));
            assert!(seen.insert(t.id.clone()), "duplicate id {}", t.id);
            let prev = last.insert(t.symbol.clone(), t.at_ms);
            assert!(
                prev.is_none_or(|p| t.at_ms > p),
                "{} not after {prev:?}",
                t.id
            );
            assert!(t.price > Decimal::ZERO);
            assert!(!t.sources.is_empty());
            // No source in the median is stale at the step.
            for s in &t.sources {
                let fresh = t.at_ms - s.ts_ms <= INDEX_STALE_MS;
                assert_eq!(
                    s.status != SourceStatus::Stale,
                    fresh,
                    "{} {}",
                    t.id,
                    s.source
                );
            }
        }
        // The whole output is also in non-decreasing grid order across symbols.
        assert!(out.windows(2).all(|w| w[0].at_ms <= w[1].at_ms));
    }

    #[test]
    fn incremental_push_equals_batch_replay() {
        let ticks = synthetic(3000, 99);
        let batch = replay(IndexConfig::default(), ticks.clone(), None);
        let mut r = Replayer::new(IndexConfig::default());
        let mut inc: Vec<IndexTick> = Vec::new();
        for t in &ticks {
            inc.extend(r.push(t, None));
        }
        inc.extend(r.finish(None));
        assert_eq!(json(&inc), json(&batch));
        // `finish` twice adds nothing.
        assert!(r.finish(None).is_empty());
    }

    #[tokio::test]
    async fn replay_feed_equals_replay_of_the_same_ticks() {
        let ticks = synthetic(2000, 5);
        let jsonl: String = ticks
            .iter()
            .map(|t| serde_json::to_string(t).unwrap() + "\n")
            .collect();
        let mut feed = ReplayFeed::from_jsonl(&jsonl, Pace::Instant).unwrap();
        let from_feed = replay_feed(&mut feed, IndexConfig::default(), None)
            .await
            .unwrap();
        // Replaying the same feed again (connect rewinds) gives the same ticks too.
        let again = replay_feed(&mut feed, IndexConfig::default(), None)
            .await
            .unwrap();
        let direct = replay(IndexConfig::default(), ticks, None);
        assert_eq!(json(&from_feed), json(&direct));
        assert_eq!(json(&again), json(&direct));
    }

    #[tokio::test]
    async fn replayed_into_the_log_twice_stores_once() {
        let ticks = replay(IndexConfig::default(), synthetic(3000, 11), None);
        let log = Arc::new(MemoryEventLog::new());
        let idx = EventLogIndex::new(log.clone());
        for _ in 0..2 {
            for t in &ticks {
                idx.append(t).await.unwrap();
            }
        }
        // The log holds each tick once: reading by time returns what a replay produced.
        for sym in ["BTCUSDT", "ETHUSDT", "SOLUSDT"] {
            let want: Vec<&IndexTick> = ticks.iter().filter(|t| t.symbol == sym).collect();
            let subject = crate::eventlog::subject(sym).unwrap();
            let seq = oxb_infra_eventlog::EventLog::last_seq(log.as_ref(), &subject)
                .await
                .unwrap();
            assert_eq!(seq, want.len() as u64, "{sym}");
            let latest = idx.latest(sym).await.unwrap().unwrap();
            assert_eq!(&latest, *want.last().unwrap());
            let mid = want[want.len() / 2];
            assert_eq!(
                &idx.first_at_or_after(sym, mid.at_ms)
                    .await
                    .unwrap()
                    .unwrap(),
                mid
            );
        }
    }

    #[test]
    fn replay_from_disk_order_independence_of_symbols() {
        // Interleaving of symbols in the file does not change any one symbol's series.
        // No late ticks: a timestamp behind the file order is seen by whichever step comes next
        // in the file, which depends on the other symbols.
        let ticks = synthetic_with(3000, 21, false);
        let all = replay(IndexConfig::default(), ticks.clone(), None);
        let only: Vec<Tick> = ticks
            .iter()
            .filter(|t| t.symbol == "ETHUSDT")
            .cloned()
            .collect();
        let eth_alone = replay(IndexConfig::default(), only, None);
        let eth_in_all: Vec<&IndexTick> = all.iter().filter(|t| t.symbol == "ETHUSDT").collect();
        // The grid starts at the first tick of the file, so the alone run may start later or end
        // earlier; the ticks of the overlap must be equal.
        let by_id: std::collections::BTreeMap<&str, &&IndexTick> =
            eth_in_all.iter().map(|t| (t.id.as_str(), t)).collect();
        let mut compared = 0;
        for t in &eth_alone {
            if let Some(o) = by_id.get(t.id.as_str()) {
                assert_eq!(t, **o, "{}", t.id);
                compared += 1;
            }
        }
        assert!(compared > 100, "{compared}");
    }
}
