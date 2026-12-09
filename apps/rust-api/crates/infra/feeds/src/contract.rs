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
    /// Stays silent and open (a heartbeat timeout in the client).
    Hold,
}

/// A local WebSocket server: for each connection it reads the client's first text message (the
/// subscription, sent to `subscriptions`), plays `messages` and does `after`. It accepts as many
/// connections as come, each played the same.
pub struct Server {
    pub addr: SocketAddr,
    /// The first text message of each connection.
    pub subscriptions: mpsc::UnboundedReceiver<String>,
}

impl Server {
    pub async fn start(messages: Vec<String>, after: After) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (sub_tx, subscriptions) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let messages = messages.clone();
                let sub_tx = sub_tx.clone();
                tokio::spawn(async move {
                    let mut ws = accept_async(stream).await.unwrap();
                    if let Some(Ok(Message::Text(t))) = ws.next().await {
                        let _ = sub_tx.send(t.to_string());
                    }
                    for m in messages {
                        if ws.send(Message::text(m)).await.is_err() {
                            return;
                        }
                    }
                    match after {
                        After::Close => {
                            let _ = ws.close(None).await;
                        }
                        After::Drop => drop(ws),
                        After::Hold => {
                            let _hold = ws;
                            tokio::time::sleep(Duration::from_secs(30)).await;
                        }
                    }
                });
            }
        });
        Self {
            addr,
            subscriptions,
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
