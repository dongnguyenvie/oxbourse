//! `oxb_infra_pubsub`: publish messages to topics (RB-1 Design).
//!
//! Delivery goes to every subscriber of the topic, at most once, with no persistence: a
//! subscriber whose buffer is full misses messages, as with Redis pub/sub. Drivers behind cargo
//! features: `memory` (tokio broadcast, default) and `redis`.

#![deny(missing_docs)]
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;

#[cfg(feature = "contract")]
pub mod contract;
#[cfg(feature = "memory")]
pub mod memory;
#[cfg(feature = "redis")]
pub mod redis_driver;

/// Default per-subscriber buffer.
pub const DEFAULT_BUFFER: usize = 64;

/// Pub/sub failure.
#[derive(Debug, thiserror::Error)]
pub enum PubSubError {
    /// A call after `close`.
    #[error("pubsub: closed")]
    Closed,
    /// The backend failed (connection, protocol).
    #[error("pubsub: backend: {0}")]
    Backend(String),
}

/// Result of this crate's fallible operations.
pub type Result<T> = std::result::Result<T, PubSubError>;

/// One published payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Topic.
    pub topic: String,
    /// Payload.
    pub payload: Vec<u8>,
}

/// What [`Subscription::recv_delivery`] yields: a message, or how many messages this subscriber missed
/// since the last delivery (its buffer was full), so a consumer can report the loss (MKD-28).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    /// The next message.
    Message(Message),
    /// This many messages were dropped for this subscriber before the next one.
    Lagged(u64),
}

/// Receives the messages of one topic until dropped or the pub/sub is closed.
///
/// Dropping it (or [`Subscription::close`]) releases everything the driver holds for it at once:
/// no task, buffer or backend subscription outlives it.
pub struct Subscription {
    inner: Inner,
    /// Driver cleanup run on drop, after the receiver is gone.
    guard: Option<Box<dyn Send + Sync>>,
}

enum Inner {
    /// Fed by a forwarder that counts in `dropped` what a full buffer refused.
    Mpsc(tokio::sync::mpsc::Receiver<Message>, Arc<AtomicU64>),
    #[cfg(feature = "memory")]
    Broadcast(Option<tokio::sync::broadcast::Receiver<Message>>),
}

impl Subscription {
    /// A subscription fed through `rx`; the forwarder adds to `dropped` each message it could
    /// not queue; `guard` is dropped when the subscription ends.
    #[cfg_attr(not(feature = "redis"), allow(dead_code))]
    pub(crate) fn new(
        rx: tokio::sync::mpsc::Receiver<Message>,
        dropped: Arc<AtomicU64>,
        guard: impl Send + Sync + 'static,
    ) -> Self {
        Self {
            inner: Inner::Mpsc(rx, dropped),
            guard: Some(Box::new(guard)),
        }
    }

    /// A subscription reading a broadcast channel directly (no forwarder task).
    #[cfg(feature = "memory")]
    pub(crate) fn broadcast(
        rx: tokio::sync::broadcast::Receiver<Message>,
        guard: impl Send + Sync + 'static,
    ) -> Self {
        Self {
            inner: Inner::Broadcast(Some(rx)),
            guard: Some(Box::new(guard)),
        }
    }

    /// The next message; `None` once the subscription ended. A lagging subscriber skips what it
    /// missed (at most once); [`Subscription::recv_delivery`] reports it instead.
    pub async fn recv(&mut self) -> Option<Message> {
        loop {
            match self.recv_delivery().await? {
                Delivery::Message(m) => return Some(m),
                Delivery::Lagged(_) => {}
            }
        }
    }

    /// The next message, or [`Delivery::Lagged`] with the count of messages this subscriber
    /// missed before it (MKD-28); `None` once the subscription ended.
    pub async fn recv_delivery(&mut self) -> Option<Delivery> {
        match &mut self.inner {
            Inner::Mpsc(rx, dropped) => {
                let lost = dropped.swap(0, Ordering::Relaxed);
                if lost > 0 {
                    return Some(Delivery::Lagged(lost));
                }
                rx.recv().await.map(Delivery::Message)
            }
            #[cfg(feature = "memory")]
            Inner::Broadcast(rx) => match rx.as_mut()?.recv().await {
                Ok(m) => Some(Delivery::Message(m)),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    Some(Delivery::Lagged(n))
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => None,
            },
        }
    }

    /// Ends the subscription and releases what the driver holds for it; `recv` then returns what
    /// was already buffered, then `None`.
    pub fn close(&mut self) {
        match &mut self.inner {
            Inner::Mpsc(rx, _) => rx.close(),
            #[cfg(feature = "memory")]
            Inner::Broadcast(rx) => *rx = None,
        }
        self.guard = None;
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        // The receiver goes first, so the guard sees it gone (memory: `receiver_count`).
        if let Inner::Mpsc(rx, _) = &mut self.inner {
            rx.close();
        }
        #[cfg(feature = "memory")]
        if let Inner::Broadcast(rx) = &mut self.inner {
            *rx = None;
        }
        self.guard = None;
    }
}

/// The publish / subscribe component.
#[allow(
    clippy::double_must_use,
    reason = "false positive of async_trait on a method that returns a Result"
)]
#[async_trait]
pub trait PubSub: Send + Sync {
    /// Publishes a payload to a topic.
    async fn publish(&self, topic: &str, payload: &[u8]) -> Result<()>;
    /// Subscribes to a topic.
    async fn subscribe(&self, topic: &str) -> Result<Subscription>;
    /// Ends every subscription; later calls fail with [`PubSubError::Closed`].
    async fn close(&self) -> Result<()>;
}
