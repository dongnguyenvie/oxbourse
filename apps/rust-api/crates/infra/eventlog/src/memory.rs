//! The `memory` driver: the in-process log of `single` mode (EXC-21). Records live in memory
//! for the life of the process; message ids are kept forever (no window). A record's time is the
//! log's [`Stamp`] at append (the system clock unless a test gives another).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use tokio::sync::watch;

use crate::{Appended, EventLog, EventLogError, ReadSource, Reader, Record, Result, Subject};

#[derive(Default)]
struct Log {
    records: Vec<Record>,
    ids: HashMap<String, u64>,
}

struct Shared {
    log: Mutex<Log>,
    /// Last sequence, for readers waiting at the tail.
    last: watch::Sender<u64>,
}

/// The time a record is stored at, ms since the Unix epoch.
pub type Stamp = Arc<dyn Fn() -> u64 + Send + Sync>;

/// Now on the system clock, ms since the Unix epoch.
fn system_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// In-process event log: one vector of records per subject.
pub struct MemoryEventLog {
    subjects: Mutex<HashMap<String, Arc<Shared>>>,
    stamp: Stamp,
}

impl Default for MemoryEventLog {
    fn default() -> Self {
        Self::with_stamp(Arc::new(system_ms))
    }
}

impl MemoryEventLog {
    /// An empty log on the system clock.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty log whose records are stored at the times `stamp` gives (tests).
    #[must_use]
    pub fn with_stamp(stamp: Stamp) -> Self {
        Self {
            subjects: Mutex::new(HashMap::new()),
            stamp,
        }
    }

    fn shared(&self, subject: &Subject) -> Arc<Shared> {
        let mut map = self.subjects.lock().unwrap_or_else(PoisonError::into_inner);
        map.entry(subject.to_string())
            .or_insert_with(|| {
                Arc::new(Shared {
                    log: Mutex::new(Log::default()),
                    last: watch::channel(0).0,
                })
            })
            .clone()
    }
}

#[async_trait]
impl EventLog for MemoryEventLog {
    async fn append(
        &self,
        subject: &Subject,
        msg_id: &str,
        payload: &[u8],
        expect_last: Option<u64>,
    ) -> Result<Appended> {
        if msg_id.is_empty() {
            return Err(EventLogError::EmptyMessageId);
        }
        let shared = self.shared(subject);
        let seq = {
            let mut log = shared.log.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(&seq) = log.ids.get(msg_id) {
                return Ok(Appended::Duplicate(seq));
            }
            let last = log.records.len() as u64;
            if let Some(expected) = expect_last
                && expected != last
            {
                return Err(EventLogError::WrongLastSequence {
                    subject: subject.to_string(),
                    expected,
                });
            }
            let seq = last + 1;
            log.records.push(Record {
                seq,
                msg_id: msg_id.to_owned(),
                payload: payload.to_vec(),
                at_ms: (self.stamp)(),
            });
            log.ids.insert(msg_id.to_owned(), seq);
            seq
        };
        shared.last.send_replace(seq);
        Ok(Appended::New(seq))
    }

    async fn last_seq(&self, subject: &Subject) -> Result<u64> {
        Ok(*self.shared(subject).last.borrow())
    }

    async fn read(&self, subject: &Subject, from: u64) -> Result<Reader> {
        let shared = self.shared(subject);
        let rx = shared.last.subscribe();
        Ok(Reader::new(Box::new(MemoryReader {
            shared,
            rx,
            next: from.max(1),
        })))
    }
}

struct MemoryReader {
    shared: Arc<Shared>,
    rx: watch::Receiver<u64>,
    next: u64,
}

#[async_trait]
impl ReadSource for MemoryReader {
    async fn next(&mut self) -> Option<Result<Record>> {
        loop {
            {
                let log = self
                    .shared
                    .log
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                let idx = usize::try_from(self.next - 1).ok()?;
                if let Some(r) = log.records.get(idx) {
                    self.next += 1;
                    return Some(Ok(r.clone()));
                }
                // Mark the current value seen while holding the lock, so an append after it wakes us.
                self.rx.borrow_and_update();
            }
            // The sender lives in `shared`, which this reader holds: `changed` cannot fail.
            self.rx.changed().await.ok()?;
        }
    }
}
