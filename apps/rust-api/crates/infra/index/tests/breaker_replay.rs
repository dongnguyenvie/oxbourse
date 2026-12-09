//! Replay of a recorded breaker episode (MKD-5, MKD-14): four sources agree, split 2/2 for two
//! seconds (a disagreement trip), then agree again at the new level (a reset after
//! `INDEX_BREAKER_RESET_MS`). The same file gives the same ticks and breaker records every time,
//! and the readers of the index log skip the breaker records.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_infra_feeds::Tick;
use oxb_infra_feeds::replay::{Pace, ReplayFeed};
use oxb_infra_index::eventlog::{EventLogIndex, subject};
use oxb_infra_index::service::{Replayer, replay, replay_feed, replay_records};
use oxb_infra_index::{
    BreakerAction, BreakerReason, INDEX_BREAKER_RESET_MS, IndexConfig, IndexLog, IndexMetrics,
    IndexRecord, IndexTick,
};

const FIXTURE: &str = include_str!("../fixtures/breaker_episode.jsonl");
const T0: i64 = 1_700_000_000_000;
/// The first step that sees the 2/2 split (the split trades land at 5010..5040 ms).
const TRIP_AT: i64 = T0 + 5_250;
/// The first step after the split that sees agreement again, plus the reset window.
const RESET_AT: i64 = T0 + 7_250 + INDEX_BREAKER_RESET_MS;

fn ticks() -> Vec<Tick> {
    FIXTURE
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn json<T: serde::Serialize>(v: &[T]) -> String {
    v.iter()
        .map(|r| serde_json::to_string(r).unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

fn index_ticks(records: &[IndexRecord]) -> Vec<IndexTick> {
    records
        .iter()
        .filter_map(|r| match r {
            IndexRecord::Tick(t) => Some(t.clone()),
            IndexRecord::Breaker(_) => None,
        })
        .collect()
}

#[test]
fn the_episode_trips_and_resets_at_fixed_steps() {
    let records = replay_records(IndexConfig::default(), ticks(), None);
    let events: Vec<_> = records
        .iter()
        .filter_map(|r| match r {
            IndexRecord::Breaker(e) => Some(e),
            IndexRecord::Tick(_) => None,
        })
        .collect();
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0].breaker, BreakerAction::Tripped);
    assert_eq!(events[0].reason, BreakerReason::Disagreement);
    assert_eq!(events[0].at_ms, TRIP_AT);
    assert_eq!(events[0].id, format!("index.BTCUSDT.{TRIP_AT}.breaker"));
    assert_eq!(events[1].breaker, BreakerAction::Reset);
    assert_eq!(events[1].reason, BreakerReason::Disagreement);
    assert_eq!(events[1].at_ms, RESET_AT);

    // Frozen: no tick from the trip up to the reset step; the reset step publishes, after its
    // event, at the new level.
    let ticks = index_ticks(&records);
    assert!(
        ticks
            .iter()
            .all(|t| t.at_ms < TRIP_AT || t.at_ms >= RESET_AT)
    );
    let reset_pos = records
        .iter()
        .position(|r| matches!(r, IndexRecord::Breaker(e) if e.at_ms == RESET_AT))
        .unwrap();
    let IndexRecord::Tick(reset_tick) = &records[reset_pos + 1] else {
        panic!("the reset step's tick follows its event");
    };
    assert_eq!(reset_tick.at_ms, RESET_AT);
    assert!(reset_tick.price > rust_decimal::Decimal::from(70_000));
    let before = ticks.iter().rev().find(|t| t.at_ms < TRIP_AT).unwrap();
    assert!(before.price < rust_decimal::Decimal::from(64_001));
    // Every grid step outside the freeze published (four fresh sources, never degraded).
    let steps = (T0 + 250..=T0 + 19_750).step_by(250).count();
    let frozen = usize::try_from((RESET_AT - TRIP_AT) / 250).unwrap();
    assert_eq!(ticks.len(), steps - frozen);
    assert!(ticks.iter().all(|t| !t.degraded));
}

#[test]
fn replay_with_breaker_records_is_deterministic() {
    let first = replay_records(IndexConfig::default(), ticks(), None);
    for _ in 0..3 {
        assert_eq!(
            json(&replay_records(IndexConfig::default(), ticks(), None)),
            json(&first)
        );
    }
    // The tick-only replay is the same ticks, and pushing one tick at a time is the batch.
    assert_eq!(
        json(&replay(IndexConfig::default(), ticks(), None)),
        json(&index_ticks(&first))
    );
    let mut r = Replayer::new(IndexConfig::default());
    let mut inc = Vec::new();
    for t in ticks() {
        inc.extend(r.push_records(&t, None));
    }
    inc.extend(r.finish_records(None));
    assert_eq!(json(&inc), json(&first));
}

#[tokio::test]
async fn replay_feed_of_the_file_gives_the_same_ticks() {
    let mut feed = ReplayFeed::from_jsonl(FIXTURE, Pace::Instant).unwrap();
    let from_feed = replay_feed(&mut feed, IndexConfig::default(), None)
        .await
        .unwrap();
    assert_eq!(
        json(&from_feed),
        json(&replay(IndexConfig::default(), ticks(), None))
    );
}

#[test]
fn replay_records_the_breaker_metrics() {
    let registry = prometheus::Registry::new();
    let m = IndexMetrics::new(&registry).unwrap();
    replay_records(IndexConfig::default(), ticks(), Some(&m));
    let get = |reason: &str| m.breaker.with_label_values(&["BTCUSDT", reason]).get();
    assert_eq!(get("disagreement"), 1);
    assert_eq!(get("jump"), 0);
    assert_eq!(m.frozen.with_label_values(&["BTCUSDT"]).get(), 0, "reset");
    let frozen_steps = u64::try_from((RESET_AT - TRIP_AT) / 250).unwrap();
    assert_eq!(
        m.ticks.with_label_values(&["BTCUSDT", "frozen"]).get(),
        frozen_steps
    );
    // The same replay on a fresh registry records the same values.
    let again = IndexMetrics::new(&prometheus::Registry::new()).unwrap();
    replay_records(IndexConfig::default(), ticks(), Some(&again));
    assert_eq!(
        again.ticks.with_label_values(&["BTCUSDT", "ok"]).get(),
        m.ticks.with_label_values(&["BTCUSDT", "ok"]).get()
    );
}

async fn store(idx: &EventLogIndex, records: &[IndexRecord]) {
    for r in records {
        match r {
            IndexRecord::Tick(t) => idx.append(t).await.unwrap(),
            IndexRecord::Breaker(e) => idx.append_breaker(e).await.unwrap(),
        }
    }
}

/// MKD-14: the readers of the index log (binary rounds: `first_at_or_after`; market maker and a
/// mark reader: `latest`) skip the breaker records; records appended twice are stored once.
#[tokio::test]
async fn log_readers_skip_breaker_records() {
    let records = replay_records(IndexConfig::default(), ticks(), None);
    let log = Arc::new(MemoryEventLog::new());
    let idx = EventLogIndex::new(log.clone());
    store(&idx, &records).await;
    store(&idx, &records).await;
    let seq = oxb_infra_eventlog::EventLog::last_seq(log.as_ref(), &subject("BTCUSDT").unwrap())
        .await
        .unwrap();
    assert_eq!(seq, records.len() as u64, "each record stored once");

    let ticks = index_ticks(&records);
    assert_eq!(idx.latest("BTCUSDT").await.unwrap().as_ref(), ticks.last());
    // A time inside the freeze finds the reset step's tick, not a breaker record.
    let t = idx
        .first_at_or_after("BTCUSDT", TRIP_AT)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(t.at_ms, RESET_AT);
    let t = idx
        .first_at_or_after("BTCUSDT", RESET_AT)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(t.at_ms, RESET_AT);
    for probe in (T0..=T0 + 19_750).step_by(125) {
        let want = ticks.iter().find(|t| t.at_ms >= probe);
        assert_eq!(
            idx.first_at_or_after("BTCUSDT", probe)
                .await
                .unwrap()
                .as_ref(),
            want,
            "probe {probe}"
        );
    }
}

/// MKD-14, RSK-1: while frozen the log holds no newer tick, so `latest` keeps returning the
/// last tick before the trip and its `at_ms` ages: a reader with a staleness bound (the market
/// maker's `index_stale_ms`, a mark that needs a fresh index) sees it go stale, and a boundary
/// inside the freeze finds no tick (binary rounds wait, then void, BIN-14).
#[tokio::test]
async fn a_frozen_index_leaves_readers_a_stale_tick() {
    let records = replay_records(IndexConfig::default(), ticks(), None);
    let upto_trip: Vec<IndexRecord> = records
        .iter()
        .take_while(|r| !matches!(r, IndexRecord::Breaker(e) if e.at_ms > TRIP_AT))
        .filter(|r| match r {
            IndexRecord::Tick(t) => t.at_ms < TRIP_AT,
            IndexRecord::Breaker(e) => e.at_ms == TRIP_AT,
        })
        .cloned()
        .collect();
    let idx = EventLogIndex::new(Arc::new(MemoryEventLog::new()));
    store(&idx, &upto_trip).await;
    let latest = idx.latest("BTCUSDT").await.unwrap().unwrap();
    assert_eq!(latest.at_ms, TRIP_AT - 250, "the last tick before the trip");
    assert!(
        !latest.degraded,
        "nothing in the tick tells it is frozen; only its age"
    );
    assert_eq!(
        idx.first_at_or_after("BTCUSDT", TRIP_AT).await.unwrap(),
        None
    );
    // A breaker record is not an index tick to a reader that decodes ticks only.
    let IndexRecord::Breaker(e) = upto_trip.last().unwrap() else {
        panic!("the trip is the last record");
    };
    assert!(serde_json::from_str::<IndexTick>(&serde_json::to_string(e).unwrap()).is_err());
}
