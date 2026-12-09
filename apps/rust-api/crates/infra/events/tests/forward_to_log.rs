//! The outbox forwarder to the engines' event log (EXC-21, EXC-26): at-least-once delivery from
//! the relay, exactly-once effect in the log through the event id as message id.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_infra_eventlog::{Appended, EventLog, EventLogError, Reader, Subject};
use oxb_infra_events::{MemoryOutbox, Outbox, Relay, forward_to_log};
use oxb_infra_queue::{JobRegistry, Queue, QueueService, WorkerConfig};
use serde_json::json;

const TOPIC: &str = "wallet.depositConfirmed";

/// Fails the first `fail` appends with a backend error, then delegates.
struct Flaky {
    inner: MemoryEventLog,
    fail: AtomicUsize,
    calls: AtomicUsize,
}

#[async_trait]
impl EventLog for Flaky {
    async fn append(
        &self,
        subject: &Subject,
        msg_id: &str,
        payload: &[u8],
        expect_last: Option<u64>,
    ) -> Result<Appended, EventLogError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self
            .fail
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
        {
            return Err(EventLogError::Backend("down".into()));
        }
        self.inner
            .append(subject, msg_id, payload, expect_last)
            .await
    }
    async fn last_seq(&self, subject: &Subject) -> Result<u64, EventLogError> {
        self.inner.last_seq(subject).await
    }
    async fn read(&self, subject: &Subject, from: u64) -> Result<Reader, EventLogError> {
        self.inner.read(subject, from).await
    }
}

fn subject(p: &serde_json::Value) -> Result<Subject, String> {
    let shard = p["shard"].as_u64().ok_or("no shard")?;
    Subject::cmd("wallet", u32::try_from(shard).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

struct Rig {
    out: Arc<MemoryOutbox>,
    queue: QueueService,
    log: Arc<Flaky>,
}

fn rig(fail: usize) -> (Rig, oxb_infra_queue::Workers) {
    let queue = QueueService::memory();
    let out = Arc::new(MemoryOutbox::new(Some(
        Arc::new(queue.clone()) as Arc<dyn Queue>
    )));
    let log = Arc::new(Flaky {
        inner: MemoryEventLog::new(),
        fail: AtomicUsize::new(fail),
        calls: AtomicUsize::new(0),
    });
    let mut reg = JobRegistry::new();
    forward_to_log(
        &mut reg,
        &*out,
        "engine",
        TOPIC,
        log.clone() as Arc<dyn EventLog>,
        subject,
    )
    .unwrap();
    let workers = queue.start(reg, WorkerConfig::default()).unwrap();
    (Rig { out, queue, log }, workers)
}

async fn until(what: &str, secs: u64, mut cond: impl FnMut() -> bool) {
    for _ in 0..secs * 50 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for {what}");
}

async fn first_payload(log: &dyn EventLog, s: &Subject) -> serde_json::Value {
    let mut r = log.read(s, 0).await.unwrap();
    let rec = tokio::time::timeout(Duration::from_secs(2), r.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_slice(&rec.payload).unwrap()
}

#[tokio::test]
async fn relayed_event_lands_in_the_log_once_under_its_event_id() {
    let (rig, workers) = rig(0);
    rig.out
        .record(TOPIC, json!({"shard": 2, "amount": "5"}))
        .unwrap();
    assert_eq!(rig.out.relay_once().await.unwrap(), 1);
    let s = Subject::cmd("wallet", 2).unwrap();
    until("the append", 5, || {
        rig.log.calls.load(Ordering::SeqCst) == 1
    })
    .await;
    // relaying again finds nothing: the row is marked relayed
    assert_eq!(rig.out.relay_once().await.unwrap(), 0);
    assert_eq!(rig.log.last_seq(&s).await.unwrap(), 1);
    assert_eq!(
        first_payload(&*rig.log, &s).await,
        json!({"shard": 2, "amount": "5"})
    );
    let event_id = rig.out.published(TOPIC)[0].id.clone();
    let mut r = rig.log.read(&s, 0).await.unwrap();
    assert_eq!(r.next().await.unwrap().unwrap().msg_id, event_id);
    workers.shutdown().await;
}

#[tokio::test]
async fn a_redelivered_event_adds_nothing() {
    // The relay crashed after the enqueue and before marking the row: the event is delivered
    // again under another job id; the log keeps one record (EXC-26).
    let (rig, workers) = rig(0);
    rig.out.record(TOPIC, json!({"shard": 0})).unwrap();
    let event = rig.out.published(TOPIC)[0].clone();
    rig.out.relay_once().await.unwrap();
    let body = serde_json::to_value(&event).unwrap();
    rig.queue
        .enqueue(
            "engine.on-wallet-deposit-confirmed",
            body,
            oxb_infra_queue::EnqueueOptions::new().dedupe_id("engine:redelivery:1"),
        )
        .await
        .unwrap();
    until("both deliveries", 5, || {
        rig.log.calls.load(Ordering::SeqCst) == 2
    })
    .await;
    let s = Subject::cmd("wallet", 0).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(rig.log.last_seq(&s).await.unwrap(), 1);
    workers.shutdown().await;
}

#[tokio::test]
async fn a_backend_failure_retries_until_appended() {
    let (rig, workers) = rig(1);
    rig.out.record(TOPIC, json!({"shard": 1})).unwrap();
    rig.out.relay_once().await.unwrap();
    // the default backoff is 5 s
    until("the retry", 20, || {
        rig.log.calls.load(Ordering::SeqCst) == 2
    })
    .await;
    let s = Subject::cmd("wallet", 1).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(rig.log.last_seq(&s).await.unwrap(), 1);
    workers.shutdown().await;
}

#[tokio::test]
async fn a_payload_no_shard_owns_is_not_appended_or_retried() {
    let (rig, workers) = rig(0);
    rig.out.record(TOPIC, json!({"no": "shard"})).unwrap();
    rig.out.relay_once().await.unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(rig.log.calls.load(Ordering::SeqCst), 0);
    workers.shutdown().await;
}

#[tokio::test]
async fn the_relay_task_forwards_without_a_manual_drain() {
    let (rig, workers) = rig(0);
    let relay = Relay::new(
        rig.out.clone() as Arc<dyn Outbox>,
        Duration::from_millis(50),
    )
    .start();
    for shard in 0..3 {
        rig.out.record(TOPIC, json!({"shard": shard})).unwrap();
    }
    until("three appends", 5, || {
        rig.log.calls.load(Ordering::SeqCst) == 3
    })
    .await;
    for shard in 0..3 {
        let s = Subject::cmd("wallet", shard).unwrap();
        assert_eq!(rig.log.last_seq(&s).await.unwrap(), 1);
    }
    relay.shutdown(Duration::from_secs(2)).await;
    workers.shutdown().await;
}
