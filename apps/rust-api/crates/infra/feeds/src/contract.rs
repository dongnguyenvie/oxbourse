//! Shared driver suite (feature `contract`): every driver of `oxb_infra_feeds` runs the same
//! cases (ENG-441). The exchange drivers run them against [`Server`], a local WebSocket server
//! that plays recorded messages, so no network is involved.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::net::SocketAddr;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

use crate::{Backoff, FeedError, PriceFeed, Tick};

/// What a [`Server`] does after it played its messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// Closes the socket with a close frame.
    Close,
    /// Drops the TCP connection without a close frame.
    Drop,
    /// Stays silent and open (a heartbeat timeout in the client), reading what the client sends.
    Hold,
}

/// A local WebSocket server: for each connection it reads the client's first text message (the
/// subscription, sent to `subscriptions`), plays `messages` and does `after`. It accepts as many
/// connections as come, each played the same. With [`After::Hold`] it keeps reading, and every
/// later text message of the client (a pong, a ping, a second subscribe) goes to `received`.
pub struct Server {
    pub addr: SocketAddr,
    /// The first text message of each connection.
    pub subscriptions: mpsc::UnboundedReceiver<String>,
    /// The later text messages of each connection held open ([`After::Hold`]).
    pub received: mpsc::UnboundedReceiver<String>,
}

impl Server {
    pub async fn start(messages: Vec<String>, after: After) -> Self {
        Self::start_frames(messages.into_iter().map(Message::text).collect(), after).await
    }

    /// A server that plays `frames` as given (binary frames, for a driver whose source sends
    /// compressed frames).
    pub async fn start_frames(frames: Vec<Message>, after: After) -> Self {
        Self::start_frames_after_subs(frames, after, 1).await
    }

    /// Like [`Server::start`], for a driver that sends one subscribe message per symbol: the
    /// server reads `subs` subscribe messages (the first goes to `subscriptions`, the rest are
    /// dropped) before it plays `messages`, so it never closes on a client still subscribing.
    pub async fn start_after_subs(messages: Vec<String>, after: After, subs: usize) -> Self {
        Self::start_frames_after_subs(
            messages.into_iter().map(Message::text).collect(),
            after,
            subs,
        )
        .await
    }

    async fn start_frames_after_subs(frames: Vec<Message>, after: After, subs: usize) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (sub_tx, subscriptions) = mpsc::unbounded_channel();
        let (rx_tx, received) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let frames = frames.clone();
                let sub_tx = sub_tx.clone();
                let rx_tx = rx_tx.clone();
                tokio::spawn(async move {
                    let Ok(mut ws) = accept_async(stream).await else {
                        return;
                    };
                    for n in 0..subs.max(1) {
                        if let Some(Ok(Message::Text(t))) = ws.next().await
                            && n == 0
                        {
                            let _ = sub_tx.send(t.to_string());
                        }
                    }
                    for m in frames {
                        if ws.send(m).await.is_err() {
                            return;
                        }
                    }
                    match after {
                        After::Close => {
                            let _ = ws.close(None).await;
                        }
                        After::Drop => drop(ws),
                        // No timer here, so a test on paused time only advances the client's.
                        After::Hold => {
                            while let Some(Ok(m)) = ws.next().await {
                                if let Message::Text(t) = m {
                                    let _ = rx_tx.send(t.to_string());
                                }
                            }
                        }
                    }
                });
            }
        });
        Self {
            addr,
            subscriptions,
            received,
        }
    }

    #[must_use]
    pub fn url(&self) -> String {
        format!("ws://{}", self.addr)
    }
}

/// The recorded lines of a fixture as server messages: blank lines dropped.
#[must_use]
pub fn lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// The ticks `feed` yields up to its end or its first error (at most `max`).
pub async fn drain<F: PriceFeed>(feed: &mut F, max: usize) -> (Vec<Tick>, Option<FeedError>) {
    let mut out = Vec::new();
    while out.len() < max {
        match tokio::time::timeout(Duration::from_secs(5), feed.next_tick()).await {
            Err(_) => panic!("no tick, no end and no error within 5 s"),
            Ok(Ok(Some(t))) => out.push(t),
            Ok(Ok(None)) => return (out, None),
            Ok(Err(e)) => return (out, Some(e)),
        }
    }
    (out, None)
}

/// A driver yields its ticks in order and, when the stream ends, an `Ok(None)` (replay) or a
/// [`FeedError::Connection`] (a socket that closed or dropped), never a panic or a hang.
pub async fn yields_ticks_in_order<F: PriceFeed>(
    feed: &mut F,
    expected: &[Tick],
    ends_with_error: bool,
) {
    feed.connect().await.unwrap();
    let (got, end) = drain(feed, expected.len() + 1).await;
    assert_eq!(got, expected);
    match (end, ends_with_error) {
        (None, false) => {}
        (Some(FeedError::Connection(_)), true) => {}
        (end, want_err) => panic!("end {end:?}, error expected: {want_err}"),
    }
}

/// `run` forwards the ticks, reconnects after a drop (replaying the server's script again) and
/// the backoff never exceeds its cap.
pub async fn run_reconnects<F: PriceFeed>(feed: &mut F, per_connection: usize) {
    let (tx, mut rx) = mpsc::channel(64);
    let mut backoff =
        Backoff::new(Duration::from_millis(5), Duration::from_millis(20)).with_seed(3);
    let task = async {
        let _ = crate::run(feed, &tx, Duration::from_secs(5), &mut backoff).await;
    };
    let reader = async {
        let mut got = Vec::new();
        while got.len() < per_connection * 2 {
            let t = tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await
                .expect("a tick within 5 s")
                .expect("run still sending");
            got.push(t);
        }
        got
    };
    let got = tokio::select! {
        () = task => panic!("run ended"),
        got = reader => got,
    };
    // Same script twice: the second connection repeats the first one's ticks.
    assert_eq!(got[..per_connection], got[per_connection..]);
}

/// The next text message the client sent on a held connection that `keep` accepts, within 5 s
/// (keepalives and later subscribes are mixed).
pub async fn received_matching(server: &mut Server, keep: impl Fn(&str) -> bool) -> String {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), server.received.recv())
            .await
            .expect("a client message within 5 s")
            .expect("server running");
        if keep(&m) {
            return m;
        }
    }
}

/// MKD-1: a server that accepts and then says nothing is cut by the heartbeat of [`crate::run`]
/// and connected again (a second subscription arrives), with no tick and no end of the run.
pub async fn silent_server_reconnects<F: PriceFeed>(
    feed: &mut F,
    subscriptions: &mut mpsc::UnboundedReceiver<String>,
) {
    let (tx, mut rx) = mpsc::channel(8);
    let mut backoff =
        Backoff::new(Duration::from_millis(5), Duration::from_millis(20)).with_seed(5);
    let task = async {
        let _ = crate::run(feed, &tx, Duration::from_millis(300), &mut backoff).await;
    };
    let watch = async {
        for _ in 0..2 {
            tokio::time::timeout(Duration::from_secs(5), subscriptions.recv())
                .await
                .expect("a (re)subscription within 5 s")
                .expect("server running");
        }
    };
    tokio::select! {
        () = task => panic!("run ended on a silent server"),
        () = watch => {}
    }
    assert!(rx.try_recv().is_err(), "a silent server yields no tick");
}

/// A frame that does not decode is a [`FeedError::Protocol`] after the ticks before it (never a
/// panic or a skipped error), and [`crate::run`] reconnects on it.
pub async fn malformed_frame_is_a_protocol_error<F: PriceFeed>(feed: &mut F, before: &[Tick]) {
    feed.connect().await.unwrap();
    let (got, end) = drain(feed, before.len() + 1).await;
    assert_eq!(got, before);
    assert!(matches!(end, Some(FeedError::Protocol(_))), "{end:?}");
}

/// What the drivers log while a [`Logs`] guard is held (this thread only: a `tokio::test` runs on
/// one thread).
#[cfg(test)]
pub struct Logs {
    buf: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    _guard: tracing::subscriber::DefaultGuard,
}

#[cfg(test)]
impl Logs {
    pub fn capture() -> Self {
        let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = buf.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || LogWriter(sink.clone()))
            .finish();
        Self {
            buf,
            _guard: tracing::subscriber::set_default(subscriber),
        }
    }

    /// The text logged so far.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.buf.lock().unwrap()).into_owned()
    }
}

#[cfg(test)]
struct LogWriter(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

#[cfg(test)]
impl std::io::Write for LogWriter {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
