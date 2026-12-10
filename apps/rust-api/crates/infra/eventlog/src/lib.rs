//! `oxb_infra_eventlog`: the event log of the engines (EXC-21, decision EXC-90).
//!
//! Each engine shard reads one command subject `cmd.<engine>.<shard>` and writes one event
//! subject `evt.<engine>.<shard>`. Every subject is its own ordered log whose sequence (from 1)
//! is the engine sequence. Appends are idempotent on a message id (EXC-26) and may require the
//! current last sequence, so a second writer of a shard is refused instead of interleaving.
//! Every record carries the time the log stored it ([`Record::at_ms`]).
//! Drivers behind cargo features (ENG-587): `memory` (single mode, default) and `jetstream`
//! (NATS JetStream, cluster mode). Both pass the shared suite of the `contract` feature.
#![deny(missing_docs)]

use async_trait::async_trait;

#[cfg(feature = "contract")]
pub mod contract;
#[cfg(feature = "jetstream")]
pub mod jetstream;
#[cfg(feature = "memory")]
pub mod memory;

/// Buffer of a [`Reader`] between the driver and the consumer (bounded, EXC-28).
pub const READ_BUFFER: usize = 256;

/// Event log failure.
#[derive(Debug, thiserror::Error)]
pub enum EventLogError {
    /// A subject part is empty or holds characters other than `a-z`, `0-9` and `_`.
    #[error("eventlog: invalid subject part `{0}`")]
    InvalidSubject(String),
    /// The message id is empty.
    #[error("eventlog: empty message id")]
    EmptyMessageId,
    /// `append` required a last sequence the log no longer has: another writer appended.
    #[error("eventlog: wrong last sequence on {subject}: expected {expected}")]
    WrongLastSequence {
        /// The subject appended to.
        subject: String,
        /// The last sequence the writer expected.
        expected: u64,
    },
    /// The backend failed (connection, protocol).
    #[error("eventlog: backend: {0}")]
    Backend(String),
}

/// Result of the event log.
pub type Result<T> = std::result::Result<T, EventLogError>;

/// Which side of an engine shard a subject carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Commands into the engine (`cmd.*`).
    Cmd,
    /// Events out of the engine (`evt.*`).
    Evt,
}

impl Kind {
    /// The subject prefix.
    #[must_use]
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Cmd => "cmd",
            Kind::Evt => "evt",
        }
    }
}

/// One log: `<kind>.<engine>.<shard>`, e.g. `cmd.spot.0` (EXC-21).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Subject {
    kind: Kind,
    engine: String,
    shard: u32,
}

impl Subject {
    /// The subject of `engine` shard `shard`; `engine` is `[a-z0-9_]+`.
    ///
    /// ```
    /// use oxb_infra_eventlog::{Kind, Subject};
    /// let s = Subject::new(Kind::Cmd, "spot", 0).unwrap();
    /// assert_eq!(s.to_string(), "cmd.spot.0");
    /// ```
    ///
    /// # Errors
    /// [`EventLogError::InvalidSubject`] for an empty or invalid engine name.
    pub fn new(kind: Kind, engine: &str, shard: u32) -> Result<Self> {
        let ok = !engine.is_empty()
            && engine
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !ok {
            return Err(EventLogError::InvalidSubject(engine.to_owned()));
        }
        Ok(Self {
            kind,
            engine: engine.to_owned(),
            shard,
        })
    }

    /// Commands subject of a shard.
    ///
    /// # Errors
    /// As [`Subject::new`].
    pub fn cmd(engine: &str, shard: u32) -> Result<Self> {
        Self::new(Kind::Cmd, engine, shard)
    }

    /// Events subject of a shard.
    ///
    /// # Errors
    /// As [`Subject::new`].
    pub fn evt(engine: &str, shard: u32) -> Result<Self> {
        Self::new(Kind::Evt, engine, shard)
    }

    /// Commands or events.
    #[must_use]
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The engine name.
    #[must_use]
    pub fn engine(&self) -> &str {
        &self.engine
    }

    /// The shard number.
    #[must_use]
    pub fn shard(&self) -> u32 {
        self.shard
    }
}

impl std::fmt::Display for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.kind.prefix(), self.engine, self.shard)
    }
}

/// One stored entry of a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// Position in the subject's log, from 1, without gaps.
    pub seq: u64,
    /// The id given at append (idempotency key, EXC-26).
    pub msg_id: String,
    /// The bytes appended.
    pub payload: Vec<u8>,
    /// When the log stored the record, ms since the Unix epoch: set once at append and read back
    /// unchanged, so a consumer that decides on it decides the same on every replay (SPT-14).
    pub at_ms: u64,
}

/// Outcome of an append.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appended {
    /// Stored at this sequence.
    New(u64),
    /// The message id was already stored, at this sequence; nothing was added.
    Duplicate(u64),
}

impl Appended {
    /// The sequence of the record, new or earlier.
    #[must_use]
    pub fn seq(self) -> u64 {
        match self {
            Appended::New(s) | Appended::Duplicate(s) => s,
        }
    }
}

/// Source of a [`Reader`], implemented by each driver.
#[async_trait]
pub trait ReadSource: Send {
    /// The next record; `None` when the reader ended.
    async fn next(&mut self) -> Option<Result<Record>>;
}

/// Reads a subject from a sequence on, then follows new appends (live tail) until dropped.
pub struct Reader {
    source: Box<dyn ReadSource>,
}

impl Reader {
    /// A reader over a driver source.
    #[must_use]
    pub fn new(source: Box<dyn ReadSource>) -> Self {
        Self { source }
    }

    /// The next record in sequence order; waits for an append at the tail. `None` once the log
    /// closed; an error when the backend failed.
    pub async fn next(&mut self) -> Option<Result<Record>> {
        self.source.next().await
    }
}

/// The event log (EXC-21): one ordered, append-only log per [`Subject`].
#[allow(
    clippy::double_must_use,
    reason = "false positive of async_trait on a method that returns a Result"
)]
#[async_trait]
pub trait EventLog: Send + Sync {
    /// Appends `payload` under `msg_id`. A `msg_id` already stored returns
    /// [`Appended::Duplicate`] with its sequence and adds nothing (the JetStream driver keeps
    /// ids for its duplicate window). With `expect_last`, the append happens only when the
    /// subject's last sequence equals it (0 = empty), else [`EventLogError::WrongLastSequence`].
    async fn append(
        &self,
        subject: &Subject,
        msg_id: &str,
        payload: &[u8],
        expect_last: Option<u64>,
    ) -> Result<Appended>;

    /// The last sequence of the subject; 0 when nothing was appended.
    async fn last_seq(&self, subject: &Subject) -> Result<u64>;

    /// Reads records with `seq >= from` (0 and 1 both mean from the start), then the new ones.
    async fn read(&self, subject: &Subject, from: u64) -> Result<Reader>;
}
