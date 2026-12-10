//! One running shard (EXC-23, EXC-24, EXC-28, SPT-23..26).
//!
//! Two loops joined in one task, with one thread per book:
//!
//! - the **router** reads `cmd.<engine>.<shard>` from the snapshot's sequence on, decodes each
//!   record and hands book commands to the book's thread (bounded queue); `Open` starts a thread.
//!   For every record it queues one pending result in command order on a channel of
//!   `max_inflight` slots: when the publisher lags that far, the router stops reading (EXC-28).
//!   After a sequence that is a multiple of `snapshot_every`, and at stop, it asks every book for
//!   its state in-band, so the snapshot is the state right after that sequence;
//! - the **publisher** takes the pending results in order and appends one record per command to
//!   `evt.<engine>.<shard>` with `expect_last`, so event sequence = command sequence and a second
//!   writer is refused. A sequence the log already has (a restart replaying commands published
//!   before the crash) is not appended again: its bytes must equal the stored record, or the shard
//!   stops with [`MatchingError::Diverged`] (EXC-22). Snapshots are written here, after every
//!   record before them is published.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread::JoinHandle;

use oxb_engine_matching::codec::{self, CodecError};
use oxb_engine_matching::{
    BookState, Command, Event, EventBatch, Matcher, Outcome, RestoreError, ShardCommand, Snapshot,
    Symbol, execute_at, open_outcome,
};
use oxb_infra_eventlog::{Appended, EventLog, EventLogError, Reader, Subject};
use tokio::sync::{mpsc, oneshot};

use super::matching_service::ShardSettings;
use super::matching_store::{SnapshotStore, SnapshotStoreError};

/// Why a shard stopped with an error.
#[derive(Debug, thiserror::Error)]
pub enum MatchingError {
    /// The event log failed.
    #[error("matching: {0}")]
    Log(#[from] EventLogError),
    /// The snapshot store failed.
    #[error("matching: {0}")]
    Store(#[from] SnapshotStoreError),
    /// A snapshot or event record did not encode or decode.
    #[error("matching: {0}")]
    Codec(#[from] CodecError),
    /// The snapshot did not rebuild the books.
    #[error("matching: {0}")]
    Restore(#[from] RestoreError),
    /// The snapshot is past the event stream: events after it were lost.
    #[error("matching: snapshot at {snapshot} is past the event stream at {events}")]
    SnapshotAhead {
        /// Snapshot sequence.
        snapshot: u64,
        /// Last event sequence.
        events: u64,
    },
    /// The command stream skipped a sequence.
    #[error("matching: command stream at {found}, expected {expected}")]
    Gap {
        /// Sequence expected.
        expected: u64,
        /// Sequence read.
        found: u64,
    },
    /// A replayed command gave other bytes than the event record already published (EXC-22).
    #[error("matching: replay of {seq} differs from the published event record")]
    Diverged {
        /// The sequence.
        seq: u64,
    },
    /// The event append landed on another sequence than its command's.
    #[error("matching: event of command {expected} appended at {found}")]
    Misaligned {
        /// Command sequence.
        expected: u64,
        /// Event sequence the log gave.
        found: u64,
    },
    /// A book thread could not start or stopped answering.
    #[error("matching: book thread of {0} failed")]
    Book(String),
}

/// What a shard did before it stopped cleanly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShardReport {
    /// Sequence of the snapshot it started from (0 = none).
    pub restored_from: u64,
    /// Last command sequence published.
    pub last_seq: u64,
    /// Sequence of the last snapshot written (0 = none).
    pub last_snapshot: u64,
}

/// True when shard `shard` of `engine` lags `max_inflight` or more commands behind: the gateway
/// answers `ENGINE_BUSY` (503) instead of appending (EXC-28).
pub async fn engine_busy(
    log: &dyn EventLog,
    engine: &str,
    shard: u32,
    max_inflight: usize,
) -> Result<bool, MatchingError> {
    let cmd = log.last_seq(&Subject::cmd(engine, shard)?).await?;
    let evt = log.last_seq(&Subject::evt(engine, shard)?).await?;
    let max = u64::try_from(max_inflight).unwrap_or(u64::MAX);
    Ok(cmd.saturating_sub(evt) >= max)
}

/// Runs shard `settings.shard` until `stop` resolves (then snapshots and returns) or an error.
pub async fn run_shard(
    log: Arc<dyn EventLog>,
    store: Arc<dyn SnapshotStore>,
    settings: ShardSettings,
    stop: impl std::future::Future<Output = ()>,
) -> Result<ShardReport, MatchingError> {
    let cmd_subject = Subject::cmd(&settings.engine, settings.shard)?;
    let evt_subject = Subject::evt(&settings.engine, settings.shard)?;

    // Recovery (EXC-24): newest snapshot, then the commands after it.
    let snapshot = match store.latest(&settings.engine, settings.shard).await? {
        Some((_, bytes)) => codec::decode_snapshot(&bytes)?,
        None => Snapshot::default(),
    };
    let restored_from = snapshot.last_seq;
    let published = log.last_seq(&evt_subject).await?;
    if published < restored_from {
        return Err(MatchingError::SnapshotAhead {
            snapshot: restored_from,
            events: published,
        });
    }
    let mut books = BTreeMap::new();
    for state in &snapshot.books {
        let handle =
            BookThread::spawn(state.symbol.clone(), state.restore()?, settings.book_queue)?;
        books.insert(state.symbol.clone(), handle);
    }
    let commands = log.read(&cmd_subject, restored_from + 1).await?;
    let verify = if published > restored_from {
        Some(log.read(&evt_subject, restored_from + 1).await?)
    } else {
        None
    };
    tracing::info!(
        engine = %settings.engine,
        shard = settings.shard,
        snapshot = restored_from,
        published,
        books = books.len(),
        "matching: shard recovering"
    );

    let (tx, rx) = mpsc::channel(settings.max_inflight.max(1));
    let router = Router {
        books,
        next: restored_from + 1,
        last_snapshot: restored_from,
        settings: &settings,
        tx,
    };
    let publisher = Publisher {
        log: log.as_ref(),
        store: store.as_ref(),
        subject: &evt_subject,
        settings: &settings,
        published,
        verify,
        last_seq: restored_from,
        last_snapshot: restored_from,
    };
    let (routed, report) = tokio::join!(router.run(commands, stop), publisher.run(rx));
    let threads = routed?;
    // The routers' senders are gone: each book thread ends; join them off the runtime.
    let _ = tokio::task::spawn_blocking(move || {
        for t in threads {
            let _ = t.join();
        }
    })
    .await;
    let (last_seq, last_snapshot) = report?;
    tracing::info!(
        engine = %settings.engine,
        shard = settings.shard,
        last_seq,
        last_snapshot,
        "matching: shard stopped"
    );
    Ok(ShardReport {
        restored_from,
        last_seq,
        last_snapshot,
    })
}

/// Work for a book thread.
enum Job {
    Execute {
        seq: u64,
        command: Command,
        reply: oneshot::Sender<Vec<Event>>,
    },
    Snapshot {
        reply: oneshot::Sender<BookState>,
    },
}

/// The handle of one book's thread (EXC-23: one thread per symbol book).
struct BookThread {
    tx: mpsc::Sender<Job>,
    join: JoinHandle<()>,
}

impl BookThread {
    fn spawn(symbol: Symbol, mut matcher: Matcher, queue: usize) -> Result<Self, MatchingError> {
        let (tx, mut rx) = mpsc::channel::<Job>(queue.max(1));
        let name = symbol.to_string();
        let join = std::thread::Builder::new()
            .name(format!("book-{name}"))
            .spawn(move || {
                while let Some(job) = rx.blocking_recv() {
                    match job {
                        Job::Execute {
                            seq,
                            command,
                            reply,
                        } => {
                            let _ = reply.send(execute_at(&mut matcher, seq, &command));
                        }
                        Job::Snapshot { reply } => {
                            let _ = reply.send(BookState::of(symbol.clone(), &matcher));
                        }
                    }
                }
            })
            .map_err(|_| MatchingError::Book(name))?;
        Ok(Self { tx, join })
    }
}

/// A command's result, in command order.
enum Pending {
    Ready(EventBatch),
    Book {
        seq: u64,
        symbol: Symbol,
        events: oneshot::Receiver<Vec<Event>>,
    },
    Snapshot {
        seq: u64,
        books: Vec<(Symbol, oneshot::Receiver<BookState>)>,
    },
}

struct Router<'a> {
    books: BTreeMap<Symbol, BookThread>,
    next: u64,
    last_snapshot: u64,
    settings: &'a ShardSettings,
    tx: mpsc::Sender<Pending>,
}

impl Router<'_> {
    /// Routes until `stop`, the end of the log or a failure; returns the book threads to join.
    async fn run(
        mut self,
        mut commands: Reader,
        stop: impl std::future::Future<Output = ()>,
    ) -> Result<Vec<JoinHandle<()>>, MatchingError> {
        tokio::pin!(stop);
        let result = loop {
            let record = tokio::select! {
                biased;
                () = &mut stop => break Ok(()),
                // the publisher ended (error): nothing more is published
                () = self.tx.closed() => break Ok(()),
                r = commands.next() => r,
            };
            let record = match record {
                None => break Ok(()),
                Some(Err(e)) => break Err(MatchingError::Log(e)),
                Some(Ok(r)) => r,
            };
            if record.seq != self.next {
                break Err(MatchingError::Gap {
                    expected: self.next,
                    found: record.seq,
                });
            }
            self.next += 1;
            if let Err(e) = self.route(record.seq, record.at_ms, &record.payload).await {
                break Err(e);
            }
            if record.seq % self.settings.snapshot_every.max(1) == 0 {
                self.snapshot(record.seq).await;
            }
        };
        // clean shutdown: one more snapshot of what was routed (EXC-24)
        let last = self.next - 1;
        if result.is_ok() && last > self.last_snapshot {
            self.snapshot(last).await;
        }
        let Self { books, tx, .. } = self;
        drop(tx);
        let threads = books.into_values().map(|b| b.join).collect();
        result.map(|()| threads)
    }

    /// Routes the record of `seq` the log stored at `at_ms` (a `PlaceUntil` past its deadline is
    /// answered here, never sent to its book: SPT-14).
    async fn route(&mut self, seq: u64, at_ms: u64, payload: &[u8]) -> Result<(), MatchingError> {
        let Ok(command) = codec::decode_command(payload, seq) else {
            self.push(Pending::Ready(EventBatch {
                seq,
                symbol: None,
                outcome: Outcome::Malformed,
            }))
            .await;
            return Ok(());
        };
        let pending = match command {
            ShardCommand::Open { symbol, spec } => {
                let outcome = open_outcome(self.books.contains_key(&symbol), &spec);
                if let Outcome::Opened(spec) = outcome {
                    let matcher = Matcher::new(spec).map_err(|e| RestoreError::Spec {
                        symbol: symbol.clone(),
                        source: e,
                    })?;
                    let thread =
                        BookThread::spawn(symbol.clone(), matcher, self.settings.book_queue)?;
                    self.books.insert(symbol.clone(), thread);
                }
                Pending::Ready(EventBatch {
                    seq,
                    symbol: Some(symbol),
                    outcome,
                })
            }
            ShardCommand::Book { .. } | ShardCommand::PlaceUntil { .. } => {
                let symbol = command.symbol().clone();
                match (self.books.get(&symbol), command.book_command(at_ms)) {
                    (Some(book), Some(Ok(command))) => {
                        let (reply, events) = oneshot::channel();
                        book.tx
                            .send(Job::Execute {
                                seq,
                                command,
                                reply,
                            })
                            .await
                            .map_err(|_| MatchingError::Book(symbol.to_string()))?;
                        Pending::Book {
                            seq,
                            symbol,
                            events,
                        }
                    }
                    (Some(_), Some(Err(reject))) => Pending::Ready(EventBatch {
                        seq,
                        symbol: Some(symbol),
                        outcome: Outcome::Events(vec![reject]),
                    }),
                    // `book_command` is `Some` for every book record
                    (None, _) | (Some(_), None) => Pending::Ready(EventBatch {
                        seq,
                        symbol: Some(symbol),
                        outcome: Outcome::UnknownSymbol,
                    }),
                }
            }
        };
        self.push(pending).await;
        Ok(())
    }

    /// Asks every book for its state right after `seq` (in-band, so the cut is exact).
    async fn snapshot(&mut self, seq: u64) {
        let mut books = Vec::with_capacity(self.books.len());
        for (symbol, book) in &self.books {
            let (reply, state) = oneshot::channel();
            // a closed thread shows as a dropped reply in the publisher
            let _ = book.tx.send(Job::Snapshot { reply }).await;
            books.push((symbol.clone(), state));
        }
        self.last_snapshot = seq;
        self.push(Pending::Snapshot { seq, books }).await;
    }

    /// Queues a result; waits while `max_inflight` results are unpublished (EXC-28). A closed
    /// channel (the publisher failed) is seen by the loop through `closed()`.
    async fn push(&self, pending: Pending) {
        let _ = self.tx.send(pending).await;
    }
}

struct Publisher<'a> {
    log: &'a dyn EventLog,
    store: &'a dyn SnapshotStore,
    subject: &'a Subject,
    settings: &'a ShardSettings,
    /// Last event sequence in the log at start.
    published: u64,
    /// Reader of the records published before the restart, to compare the replay with.
    verify: Option<Reader>,
    last_seq: u64,
    last_snapshot: u64,
}

impl Publisher<'_> {
    /// Publishes until the router closes the channel; returns the last sequence and snapshot.
    async fn run(mut self, mut rx: mpsc::Receiver<Pending>) -> Result<(u64, u64), MatchingError> {
        while let Some(pending) = rx.recv().await {
            match pending {
                Pending::Ready(batch) => self.publish(&batch).await?,
                Pending::Book {
                    seq,
                    symbol,
                    events,
                } => {
                    let events = events
                        .await
                        .map_err(|_| MatchingError::Book(symbol.to_string()))?;
                    let batch = EventBatch {
                        seq,
                        symbol: Some(symbol),
                        outcome: Outcome::Events(events),
                    };
                    self.publish(&batch).await?;
                }
                Pending::Snapshot { seq, books } => {
                    let mut states = Vec::with_capacity(books.len());
                    for (symbol, state) in books {
                        states.push(
                            state
                                .await
                                .map_err(|_| MatchingError::Book(symbol.to_string()))?,
                        );
                    }
                    let bytes = codec::encode_snapshot(&Snapshot {
                        last_seq: seq,
                        books: states,
                    })?;
                    self.store
                        .put(&self.settings.engine, self.settings.shard, seq, bytes)
                        .await?;
                    self.last_snapshot = seq;
                    tracing::debug!(shard = self.settings.shard, seq, "matching: snapshot");
                }
            }
        }
        Ok((self.last_seq, self.last_snapshot))
    }

    async fn publish(&mut self, batch: &EventBatch) -> Result<(), MatchingError> {
        let seq = batch.seq;
        let bytes = codec::encode_batch(batch)?;
        if seq <= self.published {
            // replay of a command published before the restart: compare, do not append
            let stored = match self.verify.as_mut() {
                Some(reader) => reader.next().await,
                None => None,
            };
            match stored {
                Some(Ok(r)) if r.seq == seq && r.payload == bytes => {}
                Some(Err(e)) => return Err(e.into()),
                _ => return Err(MatchingError::Diverged { seq }),
            }
            if seq == self.published {
                self.verify = None;
                tracing::info!(shard = self.settings.shard, seq, "matching: shard ready");
            }
        } else {
            let msg_id = format!("{}:{seq}", self.subject);
            let at = self
                .log
                .append(self.subject, &msg_id, &bytes, Some(seq - 1))
                .await?;
            let found = match at {
                Appended::New(s) | Appended::Duplicate(s) => s,
            };
            if found != seq {
                return Err(MatchingError::Misaligned {
                    expected: seq,
                    found,
                });
            }
        }
        self.last_seq = seq;
        Ok(())
    }
}
