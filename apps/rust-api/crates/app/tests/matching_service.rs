//! The threaded matching service against its single-threaded reference (SPT-20, SPT-23..26,
//! EXC-22, EXC-24, EXC-28): `run_shard` on the memory event log publishes, for random command
//! streams over several books, exactly the event record bytes `oxb_engine_matching::Shard` gives;
//! it restarts from an older snapshot and verifies the replay against what it published; a
//! snapshot that does not match the log stops it (`Diverged`, `SnapshotAhead`); a small in-flight
//! window and book queue change nothing; `engine_busy` follows the lag. No database.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

#[path = "../../engines/matching/tests/common/mod.rs"]
mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use common::{Gen, LiveSet, Rng};
use oxb_engine_matching::codec::{
    decode_command, decode_snapshot, encode_batch, encode_command, encode_snapshot,
};
use oxb_engine_matching::{Outcome, Shard, ShardCommand, Snapshot, Symbol, SymbolSpec};
use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_infra_eventlog::{EventLog, Subject};
use oxb_mod_spot::app::matching_service::{
    MatchingError, MemorySnapshotStore, ShardSettings, SnapshotStore, SnapshotStoreError,
    engine_busy, run_shard,
};

const ENGINE: &str = "spot";
const SYMBOLS: [&str; 3] = ["BTCUSDT", "ETHUSDT", "SOLUSDT"];

/// A store that records every snapshot and can be told to serve an older one as the newest
/// (a crash after the events, before the newer snapshot was written).
#[derive(Default)]
struct Store {
    inner: MemorySnapshotStore,
    all: Mutex<Vec<(u64, Vec<u8>)>>,
    serve: Mutex<Option<(u64, Vec<u8>)>>,
}

#[async_trait]
impl SnapshotStore for Store {
    async fn put(
        &self,
        engine: &str,
        shard: u32,
        last_seq: u64,
        bytes: Vec<u8>,
    ) -> Result<(), SnapshotStoreError> {
        self.all.lock().unwrap().push((last_seq, bytes.clone()));
        self.inner.put(engine, shard, last_seq, bytes).await
    }

    async fn latest(
        &self,
        engine: &str,
        shard: u32,
    ) -> Result<Option<(u64, Vec<u8>)>, SnapshotStoreError> {
        if let Some(s) = self.serve.lock().unwrap().take() {
            return Ok(Some(s));
        }
        self.inner.latest(engine, shard).await
    }
}

/// `n` command records after `from` (sequences `from + 1 ..`), continuing a reference shard.
struct Feed {
    rng: Rng,
    gens: Vec<Gen>,
    live: Vec<LiveSet>,
    reference: Shard,
    events: Vec<Vec<u8>>,
}

impl Feed {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            gens: (0..SYMBOLS.len())
                .map(|i| Gen::new(seed + i as u64))
                .collect(),
            live: (0..SYMBOLS.len()).map(|_| LiveSet::default()).collect(),
            reference: Shard::new(),
            events: Vec::new(),
        }
    }

    fn next(&mut self) -> Vec<u8> {
        let seq = self.reference.last_seq() + 1;
        let open = usize::try_from(seq - 1).unwrap();
        let bytes = if open < SYMBOLS.len() {
            encode_command(&ShardCommand::Open {
                symbol: Symbol::new(SYMBOLS[open]).unwrap(),
                spec: SymbolSpec::new(1, 1),
            })
            .unwrap()
        } else if self.rng.chance(1) {
            vec![0xC1, 0xFF]
        } else {
            let i = usize::try_from(self.rng.range(0, SYMBOLS.len() as u64 - 1)).unwrap();
            let cmd = self.gens[i].command(self.live[i].as_slice());
            encode_command(&ShardCommand::Book {
                symbol: Symbol::new(SYMBOLS[i]).unwrap(),
                command: cmd,
            })
            .unwrap()
        };
        let decoded = decode_command(&bytes, seq).ok();
        let batch = self.reference.apply(seq, 0, decoded.as_ref());
        if let (Some(sym), Outcome::Events(ev)) = (&batch.symbol, &batch.outcome) {
            let i = SYMBOLS.iter().position(|s| *s == sym.as_str()).unwrap();
            self.live[i].track(ev);
        }
        self.events.push(encode_batch(&batch).unwrap());
        bytes
    }
}

fn settings(snapshot_every: u64, max_inflight: usize, book_queue: usize) -> ShardSettings {
    ShardSettings {
        snapshot_every,
        max_inflight,
        book_queue,
        ..ShardSettings::spot(0)
    }
}

async fn append_commands(log: &MemoryEventLog, feed: &mut Feed, n: usize) {
    let subject = Subject::cmd(ENGINE, 0).unwrap();
    for _ in 0..n {
        let seq = feed.reference.last_seq() + 1;
        let bytes = feed.next();
        log.append(&subject, &format!("cmd-{seq}"), &bytes, Some(seq - 1))
            .await
            .unwrap();
    }
}

/// Runs the shard until its event stream reaches `until`, then stops it.
async fn run_until(
    log: &Arc<MemoryEventLog>,
    store: &Arc<Store>,
    s: ShardSettings,
    until: u64,
) -> Result<oxb_mod_spot::app::matching_service::ShardReport, MatchingError> {
    let probe = Arc::clone(log);
    let stop = async move {
        let evt = Subject::evt(ENGINE, 0).unwrap();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
        while probe.last_seq(&evt).await.unwrap() < until && tokio::time::Instant::now() < deadline
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let log: Arc<dyn EventLog> = log.clone();
    let store: Arc<dyn SnapshotStore> = store.clone();
    run_shard(log, store, s, stop).await
}

/// Runs the shard until it stops by itself (an error), or 60 s.
async fn run_for(
    log: &Arc<MemoryEventLog>,
    store: &Arc<Store>,
    s: ShardSettings,
) -> Result<oxb_mod_spot::app::matching_service::ShardReport, MatchingError> {
    let log: Arc<dyn EventLog> = log.clone();
    let store: Arc<dyn SnapshotStore> = store.clone();
    run_shard(log, store, s, tokio::time::sleep(Duration::from_secs(60))).await
}

async fn published(log: &MemoryEventLog) -> Vec<Vec<u8>> {
    let subject = Subject::evt(ENGINE, 0).unwrap();
    let last = log.last_seq(&subject).await.unwrap();
    let mut r = log.read(&subject, 1).await.unwrap();
    let mut out = Vec::new();
    for want in 1..=last {
        let rec = r.next().await.unwrap().unwrap();
        assert_eq!(rec.seq, want);
        assert_eq!(
            rec.msg_id,
            format!("evt.spot.0:{want}"),
            "message id evt.<engine>.<shard>:<seq> (SPT-23)"
        );
        out.push(rec.payload);
    }
    out
}

fn assert_same(published: &[Vec<u8>], reference: &[Vec<u8>]) {
    assert_eq!(
        published.len(),
        reference.len(),
        "one event record per command"
    );
    for (i, (p, r)) in published.iter().zip(reference).enumerate() {
        assert!(p == r, "event record {} differs from the reference", i + 1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn service_matches_the_reference_and_restarts_from_snapshots() {
    let log = Arc::new(MemoryEventLog::new());
    let store = Arc::new(Store::default());
    let mut feed = Feed::new(0xABCD);
    let n1 = 20_000;
    append_commands(&log, &mut feed, n1).await;

    // first run: every record, snapshots every 997 and at the clean stop
    let report = run_until(&log, &store, settings(997, 64, 16), n1 as u64)
        .await
        .unwrap();
    assert_eq!(
        (report.restored_from, report.last_seq, report.last_snapshot),
        (0, n1 as u64, n1 as u64)
    );
    assert_same(&published(&log).await, &feed.events);
    {
        let all = store.all.lock().unwrap();
        let seqs: Vec<u64> = all.iter().map(|(s, _)| *s).collect();
        let mut want: Vec<u64> = (1..=n1 as u64).filter(|s| s % 997 == 0).collect();
        want.push(n1 as u64);
        assert_eq!(
            seqs, want,
            "a snapshot after each multiple of SNAPSHOT_EVERY and at stop"
        );
        // each snapshot is the reference state at its sequence
        let (s, bytes) = all.last().unwrap();
        assert_eq!(*s, n1 as u64);
        assert!(
            *bytes == encode_snapshot(&feed.reference.snapshot()).unwrap(),
            "final snapshot = reference"
        );
    }

    // a restart from an older snapshot replays and checks against what is published, then
    // continues with new commands
    let older = store.all.lock().unwrap()[7].clone();
    assert_eq!(older.0, 997 * 8);
    *store.serve.lock().unwrap() = Some(older.clone());
    let n2 = 5_000;
    append_commands(&log, &mut feed, n2).await;
    let total = (n1 + n2) as u64;
    let report = run_until(&log, &store, settings(1_000, 1, 1), total)
        .await
        .unwrap();
    assert_eq!((report.restored_from, report.last_seq), (older.0, total));
    assert_same(&published(&log).await, &feed.events);

    // a clean restart with nothing new: from the stop snapshot, nothing appended
    let report = run_until(&log, &store, settings(1_000, 8, 8), total)
        .await
        .unwrap();
    assert_eq!((report.restored_from, report.last_seq), (total, total));
    assert_same(&published(&log).await, &feed.events);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_snapshot_that_disagrees_with_the_log_stops_the_shard() {
    let log = Arc::new(MemoryEventLog::new());
    let store = Arc::new(Store::default());
    let mut feed = Feed::new(77);
    append_commands(&log, &mut feed, 3_000).await;
    run_until(&log, &store, settings(500, 64, 64), 3_000)
        .await
        .unwrap();

    // a tampered snapshot at 1 000: one resting order lost → its replay diverges
    let (seq, bytes) = store.all.lock().unwrap()[1].clone();
    assert_eq!(seq, 1_000);
    let mut snap: Snapshot = decode_snapshot(&bytes).unwrap();
    let book = snap
        .books
        .iter_mut()
        .find(|b| !b.orders.is_empty())
        .expect("an order rests");
    book.orders.remove(0);
    *store.serve.lock().unwrap() = Some((seq, encode_snapshot(&snap).unwrap()));
    let err = run_for(&log, &store, settings(500, 64, 64))
        .await
        .unwrap_err();
    assert!(matches!(err, MatchingError::Diverged { .. }), "{err:?}");

    // a snapshot past the event stream (events after it were lost)
    let ahead = Snapshot {
        last_seq: 3_001,
        books: Vec::new(),
    };
    *store.serve.lock().unwrap() = Some((3_001, encode_snapshot(&ahead).unwrap()));
    let err = run_for(&log, &store, settings(500, 64, 64))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            MatchingError::SnapshotAhead {
                snapshot: 3_001,
                events: 3_000
            }
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn engine_busy_follows_the_lag_between_the_streams() {
    let log = MemoryEventLog::new();
    let cmd = Subject::cmd(ENGINE, 3).unwrap();
    let evt = Subject::evt(ENGINE, 3).unwrap();
    assert!(!engine_busy(&log, ENGINE, 3, 2).await.unwrap());
    log.append(&cmd, "c1", b"x", None).await.unwrap();
    assert!(!engine_busy(&log, ENGINE, 3, 2).await.unwrap());
    log.append(&cmd, "c2", b"x", None).await.unwrap();
    assert!(
        engine_busy(&log, ENGINE, 3, 2).await.unwrap(),
        "lag 2 ≥ ENGINE_MAX_INFLIGHT 2"
    );
    log.append(&evt, "e1", b"x", None).await.unwrap();
    assert!(!engine_busy(&log, ENGINE, 3, 2).await.unwrap());
}
