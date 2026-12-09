//! The bounded send queue of one socket (MKD-21).
//!
//! Every frame for a client waits here until the socket's serve loop writes it. The queue holds
//! at most `client_queue` frames (`WS_CLIENT_QUEUE`, default 1024):
//! - an event (member or room frame, a reply) needs a free place; a full queue means the client
//!   would miss it, so the socket is closed with 4008 at once (ENG-37);
//! - a conflated stream (depth, ticker, candles, index, mark) keeps only its newest pending frame:
//!   a frame for a stream that already waits replaces it in place, so it never grows the queue
//!   past one slot per subscribed stream;
//! - a trade frame on a full queue evicts the oldest queued trade (or is itself dropped when no
//!   trade is queued) and the client gets a `gap` frame `{ stream, dropped }` before its next
//!   frames;
//! - a queue that stays full for `slow_after` (`WS_SLOW_MS`, default 5 s) closes the socket with
//!   4008.

use std::collections::{HashMap, VecDeque};
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::extract::ws::Utf8Bytes;
use serde_json::json;
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::close_code;
use crate::hub::{Ctl, kick};
use crate::streams::StreamClass;
use crate::{CloseRequest, GAP_EVENT};

/// The reason of the 4008 close frame.
pub(crate) const TOO_SLOW_REASON: &str = "too slow";

enum Item {
    /// An event: never dropped.
    Event(Utf8Bytes),
    /// A trade of a stream: dropped oldest-first when the queue is full.
    Trade(Arc<str>, Utf8Bytes),
    /// The pending frame of a conflated stream, kept in [`Queue::slots`].
    Slot(Arc<str>),
}

#[derive(Default)]
struct Queue {
    items: VecDeque<Item>,
    /// Newest pending frame per conflated stream (one [`Item::Slot`] each).
    slots: HashMap<Arc<str>, Utf8Bytes>,
    /// Trades dropped per stream since its last `gap` frame.
    gaps: HashMap<Arc<str>, u64>,
    /// Since when the queue is full (reset when it drains below the bound).
    full_since: Option<Instant>,
    closed: bool,
}

/// The send queue of one socket, shared by the pumps that fill it and the serve loop that
/// drains it.
pub(crate) struct Outbox {
    q: Mutex<Queue>,
    ready: Notify,
    ctl: Ctl,
    cap: usize,
    slow_after: Duration,
}

impl Outbox {
    pub(crate) fn new(ctl: Ctl, cap: usize, slow_after: Duration) -> Self {
        Self {
            q: Mutex::new(Queue::default()),
            ready: Notify::new(),
            ctl,
            cap: cap.max(1),
            slow_after,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Queue> {
        // Plain collection edits: a panic while holding the lock leaves them consistent.
        self.q.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Asks the socket's serve loop to close with `req` (the first request wins).
    pub(crate) fn kick(&self, req: CloseRequest) {
        kick(&self.ctl, req);
    }

    fn too_slow(&self) {
        self.kick(CloseRequest {
            code: close_code::TOO_SLOW,
            reason: TOO_SLOW_REASON.to_owned(),
        });
    }

    /// Marks the queue full (if it is) and closes the socket once it stayed full for
    /// `slow_after`.
    fn check_full(&self, q: &mut Queue) {
        if q.items.len() < self.cap {
            q.full_since = None;
            return;
        }
        let now = Instant::now();
        let since = *q.full_since.get_or_insert(now);
        if now.duration_since(since) >= self.slow_after {
            self.too_slow();
        }
    }

    /// Queues an event; a full queue closes the socket with 4008 (the client would miss it).
    /// `false` once the socket is gone.
    pub(crate) fn push_event(&self, text: Utf8Bytes) -> bool {
        let mut q = self.lock();
        if q.closed {
            return false;
        }
        if q.items.len() >= self.cap {
            drop(q);
            self.too_slow();
            return true;
        }
        q.items.push_back(Item::Event(text));
        self.check_full(&mut q);
        drop(q);
        self.ready.notify_one();
        true
    }

    /// Queues a frame of a public stream by its class. `false` once the socket is gone.
    pub(crate) fn push_stream(
        &self,
        stream: &Arc<str>,
        class: StreamClass,
        text: Utf8Bytes,
    ) -> bool {
        let mut q = self.lock();
        if q.closed {
            return false;
        }
        match class {
            StreamClass::Conflated => {
                if let Some(pending) = q.slots.get_mut(stream) {
                    *pending = text;
                    self.check_full(&mut q);
                    return true;
                }
                q.slots.insert(stream.clone(), text);
                q.items.push_back(Item::Slot(stream.clone()));
            }
            StreamClass::Trades => {
                if q.items.len() >= self.cap {
                    let oldest = q.items.iter().position(|i| matches!(i, Item::Trade(..)));
                    let dropped = match oldest.and_then(|at| q.items.remove(at)) {
                        Some(Item::Trade(s, _)) => {
                            q.items.push_back(Item::Trade(stream.clone(), text));
                            s
                        }
                        // No queued trade to evict: the new one is dropped.
                        _ => stream.clone(),
                    };
                    *q.gaps.entry(dropped).or_default() += 1;
                    self.check_full(&mut q);
                    drop(q);
                    self.ready.notify_one();
                    return true;
                }
                q.items.push_back(Item::Trade(stream.clone(), text));
            }
        }
        self.check_full(&mut q);
        drop(q);
        self.ready.notify_one();
        true
    }

    /// Reports `dropped` trades of `stream` lost before they reached this queue (the process's
    /// pub/sub subscription lagged, MKD-28): they go out in the stream's next `gap` frame.
    pub(crate) fn push_gap(&self, stream: &Arc<str>, dropped: u64) {
        let mut q = self.lock();
        if q.closed || dropped == 0 {
            return;
        }
        *q.gaps.entry(stream.clone()).or_default() += dropped;
        drop(q);
        self.ready.notify_one();
    }

    /// The next frame to write: a pending `gap` notice first, then the queue in order.
    fn pop(&self) -> Option<Utf8Bytes> {
        let mut q = self.lock();
        if let Some(stream) = q.gaps.keys().next().cloned() {
            let dropped = q.gaps.remove(&stream).unwrap_or_default();
            let gap =
                json!({ "type": GAP_EVENT, "data": { "stream": &*stream, "dropped": dropped } });
            return Some(Utf8Bytes::from(gap.to_string()));
        }
        let text = loop {
            match q.items.pop_front()? {
                Item::Event(t) | Item::Trade(_, t) => break t,
                Item::Slot(stream) => {
                    if let Some(t) = q.slots.remove(&stream) {
                        break t;
                    }
                }
            }
        };
        if q.items.len() < self.cap {
            q.full_since = None;
        }
        Some(text)
    }

    /// Waits for the next frame. Cancel safe: a frame is taken only when this returns it.
    pub(crate) async fn next(&self) -> Utf8Bytes {
        loop {
            let mut ready = pin!(self.ready.notified());
            ready.as_mut().enable();
            if let Some(text) = self.pop() {
                return text;
            }
            ready.await;
        }
    }

    /// Refuses further frames (the socket is gone) and frees what was queued.
    pub(crate) fn close(&self) {
        let mut q = self.lock();
        q.closed = true;
        q.items.clear();
        q.slots.clear();
        q.gaps.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::sync::watch;

    use super::Outbox;
    use crate::hub::Signal;
    use crate::streams::StreamClass;

    fn outbox(cap: usize, slow: Duration) -> (Outbox, watch::Receiver<Signal>) {
        let ctl = Arc::new(watch::channel(Signal::Run).0);
        let rx = ctl.subscribe();
        (Outbox::new(ctl, cap, slow), rx)
    }

    fn drain(o: &Outbox) -> Vec<String> {
        std::iter::from_fn(|| o.pop())
            .map(|t| t.as_str().to_owned())
            .collect()
    }

    #[test]
    fn conflated_keeps_the_newest_in_place() {
        let (o, _rx) = outbox(8, Duration::from_secs(5));
        let depth: Arc<str> = Arc::from("depth.BTCUSDT");
        o.push_event("e1".into());
        o.push_stream(&depth, StreamClass::Conflated, "d1".into());
        o.push_event("e2".into());
        o.push_stream(&depth, StreamClass::Conflated, "d2".into());
        assert_eq!(drain(&o), ["e1", "d2", "e2"]);
    }

    #[test]
    fn trades_drop_oldest_with_a_gap() {
        let (o, rx) = outbox(3, Duration::from_secs(5));
        let t: Arc<str> = Arc::from("trades.BTCUSDT");
        for n in 1..=5 {
            o.push_stream(&t, StreamClass::Trades, format!("t{n}").into());
        }
        let out = drain(&o);
        assert_eq!(
            out[0],
            r#"{"data":{"dropped":2,"stream":"trades.BTCUSDT"},"type":"gap"}"#
        );
        assert_eq!(&out[1..], ["t3", "t4", "t5"]);
        assert_eq!(*rx.borrow(), Signal::Run);
    }

    #[test]
    fn full_queue_kicks_on_an_event() {
        let (o, rx) = outbox(1, Duration::from_secs(5));
        o.push_event("e1".into());
        o.push_event("e2".into());
        assert!(matches!(&*rx.borrow(), Signal::Kick(r) if r.code == 4008));
    }

    #[test]
    fn full_for_slow_after_kicks() {
        let (o, rx) = outbox(1, Duration::ZERO);
        let t: Arc<str> = Arc::from("trades.BTCUSDT");
        o.push_stream(&t, StreamClass::Trades, "t1".into());
        assert!(matches!(&*rx.borrow(), Signal::Kick(r) if r.code == 4008));
    }
}
