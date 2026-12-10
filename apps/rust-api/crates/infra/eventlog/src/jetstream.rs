//! The `jetstream` driver: NATS JetStream, the event log of `cluster` mode (EXC-21, EXC-90).
//!
//! Each subject is one stream (`CMD_<engine>_<shard>` / `EVT_<engine>_<shard>`) holding only
//! that subject, so the stream sequence is the engine sequence. Message ids go in
//! `Nats-Msg-Id` (deduplicated over the stream's duplicate window) and `expect_last` in
//! `Nats-Expected-Last-Sequence`. Streams are created on first use, file storage, limits
//! retention, nothing discarded.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

use async_nats::header::{HeaderMap, NATS_EXPECTED_LAST_SEQUENCE, NATS_MESSAGE_ID};
use async_nats::jetstream::consumer::DeliverPolicy;
use async_nats::jetstream::consumer::pull::OrderedConfig;
use async_nats::jetstream::context::PublishErrorKind;
use async_nats::jetstream::stream::{Config, StorageType, Stream};
use async_nats::jetstream::{self, Context};
use async_trait::async_trait;
use futures_util::StreamExt;
use tokio::sync::mpsc;

use crate::{
    Appended, EventLog, EventLogError, READ_BUFFER, ReadSource, Reader, Record, Result, Subject,
};

/// Default duplicate window of the streams (how long message ids are remembered).
pub const DEFAULT_DUPLICATE_WINDOW: Duration = Duration::from_secs(120);

fn backend(e: impl std::fmt::Display) -> EventLogError {
    EventLogError::Backend(e.to_string())
}

/// The stream name of a subject: `CMD_spot_0` for `cmd.spot.0`.
#[must_use]
pub fn stream_name(subject: &Subject) -> String {
    format!(
        "{}_{}_{}",
        subject.kind().prefix().to_ascii_uppercase(),
        subject.engine(),
        subject.shard()
    )
}

/// Event log on NATS JetStream.
pub struct JetStreamEventLog {
    js: Context,
    duplicate_window: Duration,
    /// Streams known to exist, so an append does not ask the server each time.
    ensured: Mutex<HashSet<String>>,
}

impl JetStreamEventLog {
    /// Connects to the NATS server at `url` (`NATS_URL`).
    ///
    /// # Errors
    /// [`EventLogError::Backend`] when the connection fails.
    pub async fn connect(url: &str) -> Result<Self> {
        let client = async_nats::connect(url).await.map_err(backend)?;
        Ok(Self::with_client(client))
    }

    /// An event log over an existing client.
    #[must_use]
    pub fn with_client(client: async_nats::Client) -> Self {
        Self {
            js: jetstream::new(client),
            duplicate_window: DEFAULT_DUPLICATE_WINDOW,
            ensured: Mutex::new(HashSet::new()),
        }
    }

    /// Sets the duplicate window of streams this log creates.
    #[must_use]
    pub fn duplicate_window(mut self, window: Duration) -> Self {
        self.duplicate_window = window;
        self
    }

    async fn stream(&self, subject: &Subject) -> Result<Stream> {
        let name = stream_name(subject);
        let stream = self
            .js
            .get_or_create_stream(Config {
                name: name.clone(),
                subjects: vec![subject.to_string()],
                storage: StorageType::File,
                duplicate_window: self.duplicate_window,
                ..Config::default()
            })
            .await
            .map_err(backend)?;
        if let Ok(mut set) = self.ensured.lock() {
            set.insert(name);
        }
        Ok(stream)
    }

    async fn ensure(&self, subject: &Subject) -> Result<()> {
        let known = self
            .ensured
            .lock()
            .map(|s| s.contains(&stream_name(subject)))
            .unwrap_or(false);
        if !known {
            self.stream(subject).await?;
        }
        Ok(())
    }
}

#[async_trait]
impl EventLog for JetStreamEventLog {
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
        self.ensure(subject).await?;
        let mut headers = HeaderMap::new();
        headers.insert(NATS_MESSAGE_ID, msg_id);
        if let Some(last) = expect_last {
            headers.insert(NATS_EXPECTED_LAST_SEQUENCE, last.to_string().as_str());
        }
        let wrong = |e: &async_nats::jetstream::context::PublishError| {
            (e.kind() == PublishErrorKind::WrongLastSequence).then(|| {
                EventLogError::WrongLastSequence {
                    subject: subject.to_string(),
                    expected: expect_last.unwrap_or(0),
                }
            })
        };
        let ack = self
            .js
            .publish_with_headers(subject.to_string(), headers, payload.to_vec().into())
            .await
            .map_err(|e| wrong(&e).unwrap_or_else(|| backend(e)))?
            .await
            .map_err(|e| wrong(&e).unwrap_or_else(|| backend(e)))?;
        Ok(if ack.duplicate {
            Appended::Duplicate(ack.sequence)
        } else {
            Appended::New(ack.sequence)
        })
    }

    async fn last_seq(&self, subject: &Subject) -> Result<u64> {
        let mut stream = self.stream(subject).await?;
        let info = stream.info().await.map_err(backend)?;
        Ok(info.state.last_sequence)
    }

    async fn read(&self, subject: &Subject, from: u64) -> Result<Reader> {
        let stream = self.stream(subject).await?;
        let deliver_policy = if from <= 1 {
            DeliverPolicy::All
        } else {
            DeliverPolicy::ByStartSequence {
                start_sequence: from,
            }
        };
        let consumer = stream
            .create_consumer(OrderedConfig {
                filter_subject: subject.to_string(),
                deliver_policy,
                ..OrderedConfig::default()
            })
            .await
            .map_err(backend)?;
        let mut messages = consumer.messages().await.map_err(backend)?;
        let (tx, rx) = mpsc::channel(READ_BUFFER);
        let task = tokio::spawn(async move {
            while let Some(item) = messages.next().await {
                let out = item.map_err(backend).and_then(|m| {
                    let info = m.info().map_err(backend)?;
                    let seq = info.stream_sequence;
                    // the server's store time of the message: the same on every read
                    let at_ms = u64::try_from(info.published.unix_timestamp_nanos() / 1_000_000)
                        .unwrap_or(0);
                    let msg_id = m
                        .headers
                        .as_ref()
                        .and_then(|h| h.get(NATS_MESSAGE_ID))
                        .map(|v| v.as_str().to_owned())
                        .unwrap_or_default();
                    Ok(Record {
                        seq,
                        msg_id,
                        payload: m.payload.to_vec(),
                        at_ms,
                    })
                });
                let failed = out.is_err();
                if tx.send(out).await.is_err() || failed {
                    break;
                }
            }
            tracing::debug!("eventlog: jetstream reader ended");
        });
        Ok(Reader::new(Box::new(JetStreamReader {
            rx,
            task: task.abort_handle(),
        })))
    }
}

struct JetStreamReader {
    rx: mpsc::Receiver<Result<Record>>,
    task: tokio::task::AbortHandle,
}

#[async_trait]
impl ReadSource for JetStreamReader {
    async fn next(&mut self) -> Option<Result<Record>> {
        self.rx.recv().await
    }
}

impl Drop for JetStreamReader {
    fn drop(&mut self) {
        self.task.abort();
    }
}
