//! The `memory` driver: the in-process log of `single` mode (EXC-21). Records live in memory
//! for the life of the process; message ids are kept forever (no window).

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

/// A clock stamping appended records, ms since the Unix epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

fn wall_clock_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

struct Shared {
    log: Mutex<Log>,
    /// Last sequence, for readers waiting at the tail.
    last: watch::Sender<u64>,
}

/// In-process event log: one vector of records per subject.
pub struct MemoryEventLog {
    subjects: Mutex<HashMap<String, Arc<Shared>>>,
    clock: Clock,
}

impl Default for MemoryEventLog {
    fn default() -> Self {
        Self::with_clock(Arc::new(wall_clock_ms))
    }
}

impl MemoryEventLog {
    /// An empty log stamping records with the wall clock.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty log stamping records with `clock` (ms since the epoch), for deterministic tests.
    #[must_use]
    pub fn with_clock(clock: Clock) -> Self {
        Self {
            subjects: Mutex::new(HashMap::new()),
            clock,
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
                ts_ms: (self.clock)(),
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::atomic::{AtomicI64, Ordering};

    use super::*;

    #[tokio::test]
    async fn records_keep_the_time_of_their_append() {
        let now = Arc::new(AtomicI64::new(1_000));
        let clock = Arc::clone(&now);
        let log = MemoryEventLog::with_clock(Arc::new(move || clock.load(Ordering::SeqCst)));
        let s = Subject::evt("spot", 0).unwrap();
        log.append(&s, "a", b"1", None).await.unwrap();
        now.store(2_500, Ordering::SeqCst);
        log.append(&s, "b", b"2", None).await.unwrap();
        // A duplicate keeps the first record and its time.
        now.store(9_000, Ordering::SeqCst);
        log.append(&s, "a", b"1", None).await.unwrap();
        for _ in 0..2 {
            let mut r = log.read(&s, 1).await.unwrap();
            let first = r.next().await.unwrap().unwrap();
            let second = r.next().await.unwrap().unwrap();
            assert_eq!((first.ts_ms, second.ts_ms), (1_000, 2_500));
        }
    }
}
