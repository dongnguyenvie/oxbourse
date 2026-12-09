//! The hub: per-member socket sets on this process, routed through pub/sub.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::Duration;

use async_trait::async_trait;
use axum::extract::ws::{CloseFrame, Message, WebSocket};
use oxb_infra_pubsub::{PubSub, Subscription};
use serde_json::json;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, interval_at, timeout};

use crate::outbox::Outbox;
use crate::streams::{self, Registry, StreamSender};
use crate::{
    ClientOp, ClientRequest, CloseRequest, Closer, DEFAULT_CLIENT_QUEUE, DEFAULT_MAX_ANON_PER_IP,
    DEFAULT_MAX_ANON_TOTAL, DEFAULT_MAX_SOCKETS_PER_MEMBER, DEFAULT_SLOW_AFTER, Envelope, Frame,
    MAX_STREAMS_PER_SOCKET, Result, STREAM_ERROR_EVENT, SUBSCRIBED_EVENT, Sender, SessionCheck,
    UNSUBSCRIBED_EVENT, close_code, stream_class, stream_error,
};

const USER_TOPIC: &str = "realtime:user:";
const ROOM_TOPIC: &str = "realtime:room:";
/// Default server ping period; the session is re-checked after each ping (ENG-37).
pub const DEFAULT_PING_EVERY: Duration = Duration::from_secs(30);
/// Bound of one write (frame, ping) and of one session re-check.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a close waits for the client's close frame.
const CLOSE_WAIT: Duration = Duration::from_secs(5);
/// Reason of the 1001 close frame on shutdown.
const GOING_AWAY_REASON: &str = "server shutting down";

/// Hub settings (from `oxb_kernel_config`: `REALTIME_MAX_SOCKETS_PER_MEMBER`, `CORS_ALLOWED_ORIGINS`).
#[derive(Debug, Clone)]
pub struct HubConfig {
    /// Open sockets per member on this process; the next one closes with 4029. 0 = default.
    pub max_sockets_per_member: usize,
    /// Origins (full URLs) a browser may connect from, besides the API's own host.
    pub allowed_origins: Vec<String>,
    /// Server ping period (and session re-check); zero = [`DEFAULT_PING_EVERY`].
    pub ping_every: Duration,
    /// Bound of a socket's send queue in frames (`WS_CLIENT_QUEUE`, MKD-21); 0 = default.
    pub client_queue: usize,
    /// How long a send queue may stay full before the socket closes with 4008 (`WS_SLOW_MS`);
    /// zero = [`DEFAULT_SLOW_AFTER`].
    pub slow_after: Duration,
    /// Anonymous (public-stream) sockets per client IP on this process; the next one closes with
    /// 4029 (XAP-20). 0 = default.
    pub max_anon_per_ip: usize,
    /// Anonymous sockets in all on this process; the next one closes with 4029. 0 = default.
    pub max_anon_total: usize,
}

impl Default for HubConfig {
    fn default() -> Self {
        Self {
            max_sockets_per_member: DEFAULT_MAX_SOCKETS_PER_MEMBER,
            allowed_origins: Vec::new(),
            ping_every: DEFAULT_PING_EVERY,
            client_queue: DEFAULT_CLIENT_QUEUE,
            slow_after: DEFAULT_SLOW_AFTER,
            max_anon_per_ip: DEFAULT_MAX_ANON_PER_IP,
            max_anon_total: DEFAULT_MAX_ANON_TOTAL,
        }
    }
}

/// Who a socket belongs to: a member, or an anonymous client that reads public streams only.
#[derive(Debug, Clone)]
pub(crate) enum Who {
    Member(Member),
    /// Anonymous, with the client IP the per-IP cap counts.
    Anonymous(String),
}

/// The authenticated member behind an upgrade request (the auth guard resolves it).
#[derive(Debug, Clone)]
pub struct Member {
    /// User id.
    pub user_id: String,
    /// Session behind the token: [`Closer::close_session`] targets it.
    pub session_id: String,
    /// Access token, re-checked on every ping through [`SessionCheck`]; `None` skips the check.
    pub token: Option<String>,
}

/// What a socket's serve loop is asked to do; it only moves forward (Run → Kick | Away → Cut).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Signal {
    Run,
    /// Close with this code (session ended, too slow); the first one wins.
    Kick(CloseRequest),
    /// Shutdown: close with 1001 and wait for the client's close frame.
    Away,
    /// Shutdown deadline: drop the socket now.
    Cut,
}

pub(crate) type Ctl = Arc<watch::Sender<Signal>>;

pub(crate) fn kick(ctl: &Ctl, req: CloseRequest) {
    ctl.send_if_modified(|s| {
        if *s == Signal::Run {
            *s = Signal::Kick(req);
            true
        } else {
            false
        }
    });
}

struct Entry {
    owner: Owner,
    ctl: Ctl,
}

/// The key a socket is counted under.
#[derive(Clone)]
enum Owner {
    Member(String),
    Ip(String),
}

#[derive(Default)]
struct State {
    conns: HashMap<u64, Entry>,
    /// Open sockets per member, for the cap (O(1) per connect).
    per_member: HashMap<String, usize>,
    /// Open anonymous sockets per client IP.
    per_ip: HashMap<String, usize>,
    /// Open anonymous sockets.
    anon: usize,
    next_id: u64,
    closed: bool,
}

/// The WebSocket [`Sender`] and [`Closer`]: serves sockets and routes frames through pub/sub.
pub struct Hub {
    pub(crate) ps: Arc<dyn PubSub>,
    /// Allowed origin hosts, lowercase.
    pub(crate) origin_hosts: Vec<String>,
    max_per_member: usize,
    max_anon_per_ip: usize,
    max_anon_total: usize,
    ping_every: Duration,
    client_queue: usize,
    slow_after: Duration,
    /// Public streams this process subscribed to (MKD-20).
    streams: Registry,
    check: RwLock<Option<Arc<dyn SessionCheck>>>,
    state: Mutex<State>,
    /// Open sockets, for [`Hub::close`].
    live: watch::Sender<usize>,
}

enum Added {
    Ok(u64, Ctl),
    Closed,
    Full,
}

impl Hub {
    /// Creates a new instance.
    pub fn new(ps: Arc<dyn PubSub>, cfg: HubConfig) -> Arc<Self> {
        let origin_hosts = cfg
            .allowed_origins
            .iter()
            .filter_map(|o| crate::upgrade::origin_host(o))
            .collect();
        Arc::new(Self {
            ps,
            origin_hosts,
            max_per_member: if cfg.max_sockets_per_member == 0 {
                DEFAULT_MAX_SOCKETS_PER_MEMBER
            } else {
                cfg.max_sockets_per_member
            },
            max_anon_per_ip: if cfg.max_anon_per_ip == 0 {
                DEFAULT_MAX_ANON_PER_IP
            } else {
                cfg.max_anon_per_ip
            },
            max_anon_total: if cfg.max_anon_total == 0 {
                DEFAULT_MAX_ANON_TOTAL
            } else {
                cfg.max_anon_total
            },
            ping_every: if cfg.ping_every.is_zero() {
                DEFAULT_PING_EVERY
            } else {
                cfg.ping_every
            },
            client_queue: if cfg.client_queue == 0 {
                DEFAULT_CLIENT_QUEUE
            } else {
                cfg.client_queue
            },
            slow_after: if cfg.slow_after.is_zero() {
                DEFAULT_SLOW_AFTER
            } else {
                cfg.slow_after
            },
            streams: Registry::default(),
            check: RwLock::new(None),
            state: Mutex::new(State::default()),
            live: watch::channel(0).0,
        })
    }

    /// Plugs the session re-check run after every ping (the auth module answers it).
    pub fn set_session_check(&self, check: Arc<dyn SessionCheck>) {
        if let Ok(mut c) = self.check.write() {
            *c = Some(check);
        }
    }

    /// Open sockets on this process.
    pub fn open_sockets(&self) -> usize {
        *self.live.borrow()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic while holding the lock leaves the map consistent (plain inserts / removes).
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    async fn publish(&self, topic: String, frame: &Frame) -> Result<()> {
        let raw = serde_json::to_vec(frame)?;
        Ok(self.ps.publish(&topic, &raw).await?)
    }

    /// Refuses new sockets, closes every socket with 1001 and waits up to `budget` for their close
    /// handshakes; the sockets left are then cut and [`crate::RealtimeError::ShutdownTimeout`] is
    /// returned. A second call does nothing.
    pub async fn close(&self, budget: Duration) -> Result<()> {
        let ctls: Vec<Ctl> = {
            let mut s = self.lock();
            if s.closed {
                return Ok(());
            }
            s.closed = true;
            s.conns.values().map(|e| e.ctl.clone()).collect()
        };
        for ctl in &ctls {
            ctl.send_if_modified(|s| {
                if *s == Signal::Run {
                    *s = Signal::Away;
                    true
                } else {
                    false
                }
            });
        }
        let mut live = self.live.subscribe();
        if timeout(budget, live.wait_for(|n| *n == 0)).await.is_ok() {
            return Ok(());
        }
        let left = self.open_sockets();
        for ctl in &ctls {
            ctl.send_replace(Signal::Cut);
        }
        tracing::warn!(
            sockets = left,
            "realtime: sockets cut at the shutdown deadline"
        );
        Err(crate::RealtimeError::ShutdownTimeout(left))
    }

    fn add(&self, who: &Who) -> Added {
        let mut s = self.lock();
        if s.closed {
            return Added::Closed;
        }
        let owner = match who {
            Who::Member(m) => {
                if s.per_member.get(&m.user_id).copied().unwrap_or(0) >= self.max_per_member {
                    return Added::Full;
                }
                *s.per_member.entry(m.user_id.clone()).or_default() += 1;
                Owner::Member(m.user_id.clone())
            }
            Who::Anonymous(ip) => {
                if s.anon >= self.max_anon_total
                    || s.per_ip.get(ip).copied().unwrap_or(0) >= self.max_anon_per_ip
                {
                    return Added::Full;
                }
                s.anon += 1;
                *s.per_ip.entry(ip.clone()).or_default() += 1;
                Owner::Ip(ip.clone())
            }
        };
        let id = s.next_id;
        s.next_id += 1;
        let ctl: Ctl = Arc::new(watch::channel(Signal::Run).0);
        s.conns.insert(
            id,
            Entry {
                owner,
                ctl: ctl.clone(),
            },
        );
        self.live.send_modify(|n| *n += 1);
        Added::Ok(id, ctl)
    }

    fn remove(&self, id: u64) {
        let mut s = self.lock();
        if let Some(e) = s.conns.remove(&id) {
            match e.owner {
                Owner::Member(user_id) => dec(&mut s.per_member, user_id),
                Owner::Ip(ip) => {
                    s.anon = s.anon.saturating_sub(1);
                    dec(&mut s.per_ip, ip);
                }
            }
            self.live.send_modify(|n| *n = n.saturating_sub(1));
        }
    }

    async fn still_valid(&self, token: Option<&str>) -> bool {
        let Some(token) = token.filter(|t| !t.is_empty()) else {
            return true;
        };
        let check = self.check.read().ok().and_then(|c| c.clone());
        let Some(check) = check else { return true };
        match timeout(WRITE_TIMEOUT, check.still_valid(token)).await {
            Ok(valid) => valid,
            // A slow check keeps the socket; the next ping asks again.
            Err(_) => {
                tracing::warn!("realtime: session re-check timed out");
                true
            }
        }
    }

    /// Serves one upgraded socket until the client leaves, its session ends or the hub closes.
    pub(crate) async fn serve(self: Arc<Self>, mut socket: WebSocket, who: Who) {
        let (id, ctl) = match self.add(&who) {
            Added::Ok(id, ctl) => (id, ctl),
            Added::Closed => {
                close_socket(&mut socket, close_code::GOING_AWAY, GOING_AWAY_REASON, None).await;
                return;
            }
            Added::Full => {
                let reason = "too many sockets";
                close_socket(&mut socket, close_code::TOO_MANY_SOCKETS, reason, None).await;
                return;
            }
        };
        let _registered = Registered {
            hub: self.clone(),
            id,
        };
        let mut ctl_rx = ctl.subscribe();
        // An anonymous socket has no member topic: it only reads public streams (XAP-20).
        let (session_id, token) = match &who {
            Who::Member(m) => (m.session_id.clone(), m.token.clone()),
            Who::Anonymous(_) => (String::new(), None),
        };
        let sub = match &who {
            Who::Member(m) => match self
                .ps
                .subscribe(&format!("{USER_TOPIC}{}", m.user_id))
                .await
            {
                Ok(sub) => Some(sub),
                Err(e) => {
                    tracing::warn!(error = %e, "realtime: subscribe failed");
                    let reason = "subscribe failed";
                    close_socket(&mut socket, close_code::INTERNAL, reason, Some(&mut ctl_rx))
                        .await;
                    return;
                }
            },
            Who::Anonymous(_) => None,
        };
        let outbox = Arc::new(Outbox::new(ctl.clone(), self.client_queue, self.slow_after));
        let conn = Arc::new(Conn {
            ps: self.ps.clone(),
            session_id,
            ctl,
            out: outbox.clone(),
            rooms: Mutex::new(HashMap::new()),
        });
        let user_pump = sub.map(|sub| tokio::spawn(user_pump(conn.clone(), sub)));
        let mut subscribed: HashSet<String> = HashSet::new();

        let mut ping = interval_at(Instant::now() + self.ping_every, self.ping_every);
        // A ping without a pong by the next tick means the peer is gone.
        let mut awaiting_pong = false;
        loop {
            // A kick, shutdown or cut, seen here even when it arrived during a write.
            let signal = ctl_rx.borrow_and_update().clone();
            match signal {
                Signal::Run => {}
                Signal::Kick(req) => {
                    close_socket(&mut socket, req.code, &req.reason, Some(&mut ctl_rx)).await;
                    break;
                }
                Signal::Away => {
                    let (code, reason) = (close_code::GOING_AWAY, GOING_AWAY_REASON);
                    close_socket(&mut socket, code, reason, Some(&mut ctl_rx)).await;
                    break;
                }
                Signal::Cut => break,
            }
            tokio::select! {
                _ = ctl_rx.changed() => {}
                incoming = socket.recv() => match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Pong(_))) => awaiting_pong = false,
                    Some(Ok(Message::Ping(_))) => {}
                    // A subscribe / unsubscribe request; any other data frame is refused (1003).
                    Some(Ok(Message::Text(text))) => {
                        let Ok(req) = serde_json::from_str::<ClientRequest>(text.as_str()) else {
                            let (code, reason) = (close_code::UNSUPPORTED_DATA, "unsupported message");
                            close_socket(&mut socket, code, reason, Some(&mut ctl_rx)).await;
                            break;
                        };
                        if let Err(e) = self.request(id, &outbox, &mut subscribed, req).await {
                            tracing::warn!(error = %e, "realtime: stream subscribe failed");
                            let reason = "subscribe failed";
                            close_socket(&mut socket, close_code::INTERNAL, reason, Some(&mut ctl_rx)).await;
                            break;
                        }
                    }
                    Some(Ok(Message::Binary(_))) => {
                        let (code, reason) = (close_code::UNSUPPORTED_DATA, "unsupported message");
                        close_socket(&mut socket, code, reason, Some(&mut ctl_rx)).await;
                        break;
                    }
                    // Above MAX_INBOUND_MESSAGE: refused before it is buffered (1009).
                    Some(Err(e)) if too_big(&e) => {
                        let (code, reason) = (close_code::MESSAGE_TOO_BIG, "message too big");
                        close_socket(&mut socket, code, reason, Some(&mut ctl_rx)).await;
                        break;
                    }
                    Some(Err(_)) => break,
                },
                text = outbox.next() => {
                    // A write blocked on a slow client yields to a kick (MKD-21: 4008 after
                    // WS_SLOW_MS, not after WRITE_TIMEOUT); the loop then closes the socket.
                    tokio::select! {
                        sent = send(&mut socket, Message::Text(text)) => if !sent {
                            break;
                        },
                        _ = ctl_rx.changed() => {}
                    }
                }
                _ = ping.tick() => {
                    if awaiting_pong {
                        break;
                    }
                    awaiting_pong = true;
                    if !send(&mut socket, Message::Ping(Default::default())).await {
                        break;
                    }
                    if !self.still_valid(token.as_deref()).await {
                        let (code, reason) = (close_code::SESSION_ENDED, "session ended");
                        close_socket(&mut socket, code, reason, Some(&mut ctl_rx)).await;
                        break;
                    }
                }
            }
        }
        if let Some(pump) = user_pump {
            pump.abort();
        }
        outbox.close();
        conn.leave_all();
        for stream in subscribed {
            self.streams.unsubscribe(&stream, id).await;
        }
    }

    /// Runs a subscribe / unsubscribe request and queues its reply; `Err` when the pub/sub
    /// refused a subscription (the socket closes with 1011). A request with an unknown name or
    /// above [`MAX_STREAMS_PER_SOCKET`] changes nothing and answers `streamError`.
    async fn request(
        &self,
        id: u64,
        outbox: &Arc<Outbox>,
        subscribed: &mut HashSet<String>,
        req: ClientRequest,
    ) -> Result<()> {
        let mut names: Vec<String> = Vec::new();
        for s in req.streams {
            if !names.contains(&s) {
                names.push(s);
            }
        }
        let unknown: Vec<&String> = names.iter().filter(|s| stream_class(s).is_none()).collect();
        let error = |code: &str, streams: &[&String]| json!({ "type": STREAM_ERROR_EVENT, "data": { "id": req.id, "code": code, "streams": streams } });
        let reply = if !unknown.is_empty() {
            error(stream_error::STREAM_UNKNOWN, &unknown)
        } else {
            match req.op {
                ClientOp::Subscribe => {
                    let new: Vec<&String> =
                        names.iter().filter(|s| !subscribed.contains(*s)).collect();
                    if subscribed.len() + new.len() > MAX_STREAMS_PER_SOCKET {
                        error(stream_error::TOO_MANY_STREAMS, &new)
                    } else {
                        for s in new {
                            let class = stream_class(s).unwrap_or(streams::StreamClass::Conflated);
                            self.streams
                                .subscribe(&self.ps, s, class, id, outbox.clone())
                                .await?;
                            subscribed.insert(s.clone());
                        }
                        json!({ "type": SUBSCRIBED_EVENT, "data": { "id": req.id, "streams": names } })
                    }
                }
                ClientOp::Unsubscribe => {
                    for s in &names {
                        if subscribed.remove(s) {
                            self.streams.unsubscribe(s, id).await;
                        }
                    }
                    json!({ "type": UNSUBSCRIBED_EVENT, "data": { "id": req.id, "streams": names } })
                }
            }
        };
        outbox.push_event(reply.to_string().into());
        Ok(())
    }
}

/// `true` when a read failed because the client's frame or message is above the limit.
fn too_big(e: &axum::Error) -> bool {
    use tungstenite::error::{CapacityError, Error};
    matches!(
        std::error::Error::source(e).and_then(|s| s.downcast_ref::<Error>()),
        Some(Error::Capacity(
            CapacityError::MessageTooLong { .. } | CapacityError::TooManyHeaders
        ))
    )
}

fn dec(map: &mut HashMap<String, usize>, key: String) {
    if let std::collections::hash_map::Entry::Occupied(mut n) = map.entry(key) {
        *n.get_mut() = n.get().saturating_sub(1);
        if *n.get() == 0 {
            n.remove();
        }
    }
}

/// Removes the socket from the hub when its serve loop ends, however it ends.
struct Registered {
    hub: Arc<Hub>,
    id: u64,
}

impl Drop for Registered {
    fn drop(&mut self) {
        self.hub.remove(self.id);
    }
}

/// Writes one frame within [`WRITE_TIMEOUT`]; `false` when the socket is gone.
async fn send(socket: &mut WebSocket, msg: Message) -> bool {
    matches!(timeout(WRITE_TIMEOUT, socket.send(msg)).await, Ok(Ok(())))
}

/// Sends a close frame and waits for the client's one (bounded by [`CLOSE_WAIT`], cut short by
/// [`Signal::Cut`]).
async fn close_socket(
    socket: &mut WebSocket,
    code: u16,
    reason: &str,
    ctl: Option<&mut watch::Receiver<Signal>>,
) {
    let frame = CloseFrame {
        code,
        reason: reason.to_owned().into(),
    };
    if !send(socket, Message::Close(Some(frame))).await {
        return;
    }
    let drain = async {
        while let Some(Ok(msg)) = socket.recv().await {
            if matches!(msg, Message::Close(_)) {
                break;
            }
        }
    };
    let cut = async {
        match ctl {
            Some(rx) => {
                let _ = rx.wait_for(|s| *s == Signal::Cut).await;
            }
            None => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = drain => {}
        _ = cut => {}
        _ = tokio::time::sleep(CLOSE_WAIT) => {}
    }
}

/// State of one socket shared with its pub/sub pumps.
struct Conn {
    ps: Arc<dyn PubSub>,
    session_id: String,
    ctl: Ctl,
    out: Arc<Outbox>,
    rooms: Mutex<HashMap<String, JoinHandle<()>>>,
}

impl Conn {
    fn rooms(&self) -> MutexGuard<'_, HashMap<String, JoinHandle<()>>> {
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Queues an envelope; a full queue means the client would miss it: close with 4008
    /// (MKD-21). `false` once the socket is gone.
    fn deliver(&self, envelope: &Envelope) -> bool {
        let Ok(text) = serde_json::to_string(envelope) else {
            return true;
        };
        self.out.push_event(text.into())
    }

    async fn join(self: &Arc<Self>, room: String) {
        if self.rooms().contains_key(&room) {
            return;
        }
        let sub = match self.ps.subscribe(&format!("{ROOM_TOPIC}{room}")).await {
            Ok(sub) => sub,
            Err(e) => {
                tracing::warn!(room = %room, error = %e, "realtime: join failed");
                return;
            }
        };
        // Joined meanwhile by another frame: the new subscription is dropped.
        if let std::collections::hash_map::Entry::Vacant(slot) = self.rooms().entry(room) {
            slot.insert(tokio::spawn(room_pump(self.clone(), sub)));
        }
    }

    fn leave(&self, room: &str) {
        if let Some(pump) = self.rooms().remove(room) {
            pump.abort();
        }
    }

    fn leave_all(&self) {
        for (_, pump) in self.rooms().drain() {
            pump.abort();
        }
    }
}

/// The pub/sub ended a subscription (its backend connection was lost): the socket would miss
/// events from now on, so it is closed with 1011 and the client reconnects and refetches.
fn subscription_lost(conn: &Conn) {
    kick(
        &conn.ctl,
        CloseRequest {
            code: close_code::INTERNAL,
            reason: "subscription lost".to_owned(),
        },
    );
}

/// Frames of the member topic: envelopes, join / leave and close requests.
async fn user_pump(conn: Arc<Conn>, mut sub: Subscription) {
    loop {
        let Some(msg) = sub.recv().await else {
            subscription_lost(&conn);
            return;
        };
        let Ok(frame) = serde_json::from_slice::<Frame>(&msg.payload) else {
            continue;
        };
        if let Some(req) = frame.close {
            if frame.session.is_empty() || frame.session == conn.session_id {
                kick(&conn.ctl, req);
            }
        } else if !frame.join.is_empty() {
            conn.join(frame.join).await;
        } else if !frame.leave.is_empty() {
            conn.leave(&frame.leave);
        } else if let Some(e) = frame.envelope
            && !conn.deliver(&e)
        {
            break;
        }
    }
}

/// Envelopes of one room topic.
async fn room_pump(conn: Arc<Conn>, mut sub: Subscription) {
    loop {
        let Some(msg) = sub.recv().await else {
            subscription_lost(&conn);
            return;
        };
        if let Ok(Frame {
            envelope: Some(e), ..
        }) = serde_json::from_slice::<Frame>(&msg.payload)
            && !conn.deliver(&e)
        {
            break;
        }
    }
}

#[async_trait]
impl Sender for Hub {
    async fn send_to_user(&self, user_id: &str, envelope: &Envelope) -> Result<()> {
        let frame = Frame {
            envelope: Some(envelope.clone()),
            ..Frame::default()
        };
        self.publish(format!("{USER_TOPIC}{user_id}"), &frame).await
    }

    async fn send_to_room(&self, room: &str, envelope: &Envelope) -> Result<()> {
        let frame = Frame {
            envelope: Some(envelope.clone()),
            ..Frame::default()
        };
        self.publish(format!("{ROOM_TOPIC}{room}"), &frame).await
    }

    async fn join(&self, user_id: &str, room: &str) -> Result<()> {
        let frame = Frame {
            join: room.to_owned(),
            ..Frame::default()
        };
        self.publish(format!("{USER_TOPIC}{user_id}"), &frame).await
    }

    async fn leave(&self, user_id: &str, room: &str) -> Result<()> {
        let frame = Frame {
            leave: room.to_owned(),
            ..Frame::default()
        };
        self.publish(format!("{USER_TOPIC}{user_id}"), &frame).await
    }
}

#[async_trait]
impl StreamSender for Hub {
    async fn send_to_stream(&self, stream: &str, data: &serde_json::Value) -> Result<()> {
        streams::publish(self.ps.as_ref(), stream, data).await
    }
}

#[async_trait]
impl Closer for Hub {
    async fn close_user(&self, user_id: &str, code: u16, reason: &str) -> Result<()> {
        let frame = Frame {
            close: Some(CloseRequest {
                code,
                reason: reason.to_owned(),
            }),
            ..Frame::default()
        };
        self.publish(format!("{USER_TOPIC}{user_id}"), &frame).await
    }

    async fn close_session(
        &self,
        user_id: &str,
        session_id: &str,
        code: u16,
        reason: &str,
    ) -> Result<()> {
        let frame = Frame {
            close: Some(CloseRequest {
                code,
                reason: reason.to_owned(),
            }),
            session: session_id.to_owned(),
            ..Frame::default()
        };
        self.publish(format!("{USER_TOPIC}{user_id}"), &frame).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    use async_trait::async_trait;
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    use super::Signal;
    use crate::testutil::*;
    use crate::{
        Closer, Envelope, MAX_INBOUND_MESSAGE, RealtimeError, Sender, SessionCheck, close_code,
    };

    #[tokio::test]
    async fn send_to_user_fans_out_across_hubs() {
        // Two processes on one pub/sub: the sender is on hub B, the sockets on A and B.
        let ps = pubsub();
        let (a, b) = (hub(&ps, 0), hub(&ps, 0));
        let (addr_a, addr_b) = (serve(&a).await, serve(&b).await);
        let mut u1_a = connect(addr_a, "user=u1").await;
        let mut u1_a2 = connect(addr_a, "user=u1&session=s2").await;
        let mut u1_b = connect(addr_b, "user=u1").await;
        let mut u2_a = connect(addr_a, "user=u2").await;
        wait_sockets(&a, 3).await;
        wait_sockets(&b, 1).await;
        // The subscriptions are made right after the upgrade: give them a moment.
        tokio::time::sleep(Duration::from_millis(100)).await;

        b.send_to_user("u1", &envelope("hello", 1)).await.unwrap();
        for ws in [&mut u1_a, &mut u1_a2, &mut u1_b] {
            let e = next_envelope(ws).await;
            assert_eq!(e, envelope("hello", 1));
        }
        assert!(silent(&mut u2_a, 200).await, "another member gets nothing");
    }

    #[tokio::test]
    async fn public_stream_subscribes_once_per_process() {
        use crate::StreamSender;
        let ps = pubsub();
        let (a, b) = (hub(&ps, 0), hub(&ps, 0));
        let addr = serve(&a).await;
        let mut c1 = connect(addr, "user=u1").await;
        let mut c2 = connect(addr, "user=u2").await;
        wait_sockets(&a, 2).await;
        let sub = r#"{"op":"subscribe","streams":["trades.BTCUSDT"],"id":7}"#;
        for ws in [&mut c1, &mut c2] {
            ws.send(Message::Text(sub.into())).await.unwrap();
            let e = next_envelope(ws).await;
            assert_eq!(e.kind, "subscribed");
            assert_eq!(e.data["id"], 7);
        }
        assert_eq!(a.streams.len().await, 1, "one subscription for two sockets");

        // Published by another process: both sockets get the frame.
        b.send_to_stream("trades.BTCUSDT", &serde_json::json!({ "p": "1" }))
            .await
            .unwrap();
        for ws in [&mut c1, &mut c2] {
            let e = next_envelope(ws).await;
            assert_eq!(e.kind, "trades.BTCUSDT");
            assert_eq!(e.data["p"], "1");
        }

        let bad = r#"{"op":"subscribe","streams":["orders.BTCUSDT"]}"#;
        c1.send(Message::Text(bad.into())).await.unwrap();
        let e = next_envelope(&mut c1).await;
        assert_eq!(e.kind, "streamError");
        assert_eq!(e.data["code"], "STREAM_UNKNOWN");
        assert!(
            b.send_to_stream("orders.X", &serde_json::json!(1))
                .await
                .is_err()
        );

        let unsub = r#"{"op":"unsubscribe","streams":["trades.BTCUSDT"]}"#;
        c1.send(Message::Text(unsub.into())).await.unwrap();
        assert_eq!(next_envelope(&mut c1).await.kind, "unsubscribed");
        assert_eq!(a.streams.len().await, 1);
        drop(c2);
        wait_sockets(&a, 1).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            a.streams.len().await,
            0,
            "the last socket drops the subscription"
        );
    }

    #[tokio::test]
    async fn join_send_to_room_leave() {
        let ps = pubsub();
        let (a, b) = (hub(&ps, 0), hub(&ps, 0));
        let (addr_a, addr_b) = (serve(&a).await, serve(&b).await);
        let mut member = connect(addr_a, "user=u1").await;
        let mut other = connect(addr_b, "user=u2").await;
        wait_sockets(&a, 1).await;
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Not joined yet.
        b.send_to_room("r1", &envelope("room", 0)).await.unwrap();
        assert!(silent(&mut member, 200).await);

        // Joined from the other process: the member's socket now listens to the room.
        b.join("u1", "r1").await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        b.send_to_room("r1", &envelope("room", 1)).await.unwrap();
        assert_eq!(next_envelope(&mut member).await, envelope("room", 1));
        // Joining twice does not deliver twice.
        b.join("u1", "r1").await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        b.send_to_room("r1", &envelope("room", 2)).await.unwrap();
        assert_eq!(next_envelope(&mut member).await, envelope("room", 2));
        assert!(silent(&mut member, 200).await);
        assert!(
            silent(&mut other, 50).await,
            "a member that did not join gets nothing"
        );

        b.leave("u1", "r1").await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        b.send_to_room("r1", &envelope("room", 3)).await.unwrap();
        assert!(silent(&mut member, 300).await);
        // The member topic still works after leaving.
        a.send_to_user("u1", &envelope("direct", 4)).await.unwrap();
        assert_eq!(next_envelope(&mut member).await, envelope("direct", 4));
    }

    #[tokio::test]
    async fn cap_closes_with_4029() {
        let ps = pubsub();
        let h = hub(&ps, 2);
        let addr = serve(&h).await;
        let mut first = connect(addr, "user=u1").await;
        let _second = connect(addr, "user=u1").await;
        wait_sockets(&h, 2).await;

        // The third is accepted, then closed with 4029 so the client sees the code.
        let mut third = connect(addr, "user=u1").await;
        let (code, _) = next_close(&mut third).await;
        assert_eq!(code, close_code::TOO_MANY_SOCKETS);
        assert_eq!(h.open_sockets(), 2);
        // The cap is per member: another member connects.
        let mut other = connect(addr, "user=u2").await;
        wait_sockets(&h, 3).await;
        // The first sockets are untouched.
        tokio::time::sleep(Duration::from_millis(100)).await;
        h.send_to_user("u1", &envelope("still", 1)).await.unwrap();
        assert_eq!(next_envelope(&mut first).await, envelope("still", 1));
        assert!(silent(&mut other, 50).await);
        // A freed slot is reusable.
        drop(first);
        wait_sockets(&h, 2).await;
        let _again = connect(addr, "user=u1").await;
        wait_sockets(&h, 3).await;
    }

    #[tokio::test]
    async fn anonymous_sockets_read_public_streams_under_ip_caps() {
        use crate::{Hub, HubConfig, StreamSender};
        let ps = pubsub();
        let h = Hub::new(
            ps.clone(),
            HubConfig {
                max_anon_per_ip: 2,
                max_anon_total: 3,
                client_queue: TEST_CLIENT_QUEUE,
                ..HubConfig::default()
            },
        );
        let addr = serve(&h).await;
        let mut a1 = connect(addr, "anon=1.1.1.1").await;
        let _a2 = connect(addr, "anon=1.1.1.1").await;
        wait_sockets(&h, 2).await;
        // Public streams reach an anonymous socket; member events never do.
        let sub = r#"{"op":"subscribe","streams":["ticker.BTCUSDT","orders.BTCUSDT"],"id":1}"#;
        a1.send(Message::Text(sub.into())).await.unwrap();
        assert_eq!(next_envelope(&mut a1).await.data["code"], "STREAM_UNKNOWN");
        let sub = r#"{"op":"subscribe","streams":["ticker.BTCUSDT"]}"#;
        a1.send(Message::Text(sub.into())).await.unwrap();
        assert_eq!(next_envelope(&mut a1).await.kind, "subscribed");
        h.send_to_stream("ticker.BTCUSDT", &serde_json::json!({ "last": "1" }))
            .await
            .unwrap();
        assert_eq!(next_envelope(&mut a1).await.kind, "ticker.BTCUSDT");

        // The third socket of one IP is closed with 4029; another IP still connects.
        let mut third = connect(addr, "anon=1.1.1.1").await;
        assert_eq!(next_close(&mut third).await.0, close_code::TOO_MANY_SOCKETS);
        let _b = connect(addr, "anon=2.2.2.2").await;
        wait_sockets(&h, 3).await;
        // The total cap counts anonymous sockets only: a member still connects.
        let mut over = connect(addr, "anon=3.3.3.3").await;
        assert_eq!(next_close(&mut over).await.0, close_code::TOO_MANY_SOCKETS);
        let _m = connect(addr, "user=u1").await;
        wait_sockets(&h, 4).await;
    }

    #[tokio::test]
    async fn slow_reader_closes_with_4008() {
        let ps = pubsub();
        let h = hub(&ps, 0);
        let addr = serve(&h).await;
        let mut slow = connect(addr, "user=u1").await;
        wait_sockets(&h, 1).await;
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Big envelopes the client does not read: kernel buffers fill, the socket's queue of
        // TEST_CLIENT_QUEUE envelopes fills, the next one kicks it. Stop as soon as it is kicked, so
        // the server's blocked write never outlasts WRITE_TIMEOUT on a loaded machine.
        let kicked = || {
            h.lock()
                .conns
                .values()
                .any(|e| *e.ctl.borrow() != Signal::Run)
        };
        let big = "x".repeat(256 * 1024);
        let e = Envelope::new("big", &big).unwrap();
        for _ in 0..(TEST_CLIENT_QUEUE * 16) {
            if kicked() {
                break;
            }
            h.send_to_user("u1", &e).await.unwrap();
            // Let the member pump queue it (and the serve loop write what it can).
            tokio::task::yield_now().await;
        }
        assert!(kicked(), "the slow socket was kicked");
        // The client reads again: it gets what was buffered, then the close frame.
        let (code, reason) = next_close(&mut slow).await;
        assert_eq!(code, close_code::TOO_SLOW);
        assert_eq!(reason, "too slow");
        wait_sockets(&h, 0).await;
    }

    #[tokio::test]
    async fn close_user_and_close_session() {
        let ps = pubsub();
        let (a, b) = (hub(&ps, 0), hub(&ps, 0));
        let (addr_a, addr_b) = (serve(&a).await, serve(&b).await);
        let mut s1 = connect(addr_a, "user=u1&session=s1").await;
        let mut s2 = connect(addr_b, "user=u1&session=s2").await;
        let mut other = connect(addr_a, "user=u2&session=s3").await;
        wait_sockets(&a, 2).await;
        tokio::time::sleep(Duration::from_millis(100)).await;

        // One session of the member, asked from the other process.
        b.close_session("u1", "s1", close_code::SESSION_ENDED, "signed out")
            .await
            .unwrap();
        let (code, reason) = next_close(&mut s1).await;
        assert_eq!((code, reason.as_str()), (4001, "signed out"));
        assert!(silent(&mut s2, 200).await, "the other session stays open");
        wait_sockets(&a, 1).await;

        // Every socket of the member.
        a.close_user("u1", close_code::SESSION_ENDED, "banned")
            .await
            .unwrap();
        let (code, reason) = next_close(&mut s2).await;
        assert_eq!((code, reason.as_str()), (4001, "banned"));
        assert!(silent(&mut other, 200).await, "another member stays open");
        wait_sockets(&b, 0).await;
        assert_eq!(a.open_sockets(), 1);
    }

    struct Check {
        valid: AtomicBool,
        asked: AtomicUsize,
        token: std::sync::Mutex<String>,
    }

    #[async_trait]
    impl SessionCheck for Check {
        async fn still_valid(&self, token: &str) -> bool {
            self.asked.fetch_add(1, Ordering::SeqCst);
            *self.token.lock().unwrap() = token.to_owned();
            self.valid.load(Ordering::SeqCst)
        }
    }

    // Real time, never a paused clock: tokio would jump virtual time past a close frame still in
    // flight on the real loopback socket (RB-9.2). A short ping period keeps it fast.
    #[tokio::test]
    async fn recheck_false_closes_with_4001() {
        let ps = pubsub();
        let h = hub_with(&ps, 0, Duration::from_millis(300));
        let check = Arc::new(Check {
            valid: AtomicBool::new(true),
            asked: AtomicUsize::new(0),
            token: Default::default(),
        });
        h.set_session_check(check.clone());
        let addr = serve(&h).await;
        let mut ws = connect(addr, "user=u1&token=tok-1").await;
        wait_sockets(&h, 1).await;

        // First ping: the token is re-checked and valid; the socket stays. The client reads
        // meanwhile, so tungstenite answers the pings.
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while check.asked.load(Ordering::SeqCst) == 0 {
            assert!(std::time::Instant::now() < deadline, "no re-check");
            assert!(silent(&mut ws, 50).await);
        }
        assert_eq!(*check.token.lock().unwrap(), "tok-1");
        assert_eq!(h.open_sockets(), 1);

        // The session ends: the next ping closes the socket with 4001.
        let asked = check.asked.load(Ordering::SeqCst);
        check.valid.store(false, Ordering::SeqCst);
        let (code, reason) = next_close(&mut ws).await;
        assert_eq!((code, reason.as_str()), (4001, "session ended"));
        assert!(check.asked.load(Ordering::SeqCst) > asked);
        wait_sockets(&h, 0).await;
    }

    #[tokio::test]
    async fn data_frame_closes_with_1003() {
        let h = hub(&pubsub(), 0);
        let addr = serve(&h).await;
        let mut ws = connect(addr, "user=u1").await;
        wait_sockets(&h, 1).await;
        ws.send(Message::Text("hello".into())).await.unwrap();
        let (code, _) = next_close(&mut ws).await;
        assert_eq!(code, close_code::UNSUPPORTED_DATA);
        wait_sockets(&h, 0).await;
    }

    #[tokio::test]
    async fn oversized_message_closes_with_1009() {
        let h = hub(&pubsub(), 0);
        let addr = serve(&h).await;
        let mut ws = connect(addr, "user=u1").await;
        wait_sockets(&h, 1).await;
        // Far above the limit: refused from its header, never buffered whole.
        let big = vec![0u8; 1024 * 1024];
        assert!(big.len() > MAX_INBOUND_MESSAGE);
        let _ = ws.send(Message::Binary(big.into())).await;
        let (code, _) = next_close(&mut ws).await;
        assert_eq!(code, close_code::MESSAGE_TOO_BIG);
        wait_sockets(&h, 0).await;
    }

    #[tokio::test]
    async fn lost_subscription_closes_with_1011() {
        let ps = pubsub();
        let h = hub(&ps, 0);
        let addr = serve(&h).await;
        let mut ws = connect(addr, "user=u1").await;
        wait_sockets(&h, 1).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        // The pub/sub ends every subscription (as the redis driver does when its connection
        // drops): the socket would miss events, so the client is told to reconnect.
        ps.close().await.unwrap();
        let (code, reason) = next_close(&mut ws).await;
        assert_eq!(
            (code, reason.as_str()),
            (close_code::INTERNAL, "subscription lost")
        );
        wait_sockets(&h, 0).await;
    }

    #[tokio::test]
    async fn no_token_skips_the_recheck() {
        let ps = pubsub();
        let h = hub(&ps, 0);
        let check = Arc::new(Check {
            valid: AtomicBool::new(false),
            asked: AtomicUsize::new(0),
            token: Default::default(),
        });
        h.set_session_check(check.clone());
        // `token` absent: `Member::token` is None, the check is skipped.
        let addr = serve(&h).await;
        let _ws = connect(addr, "user=u1").await;
        wait_sockets(&h, 1).await;
        assert!(h.still_valid(None).await);
        assert!(h.still_valid(Some("")).await);
        assert!(!h.still_valid(Some("x")).await);
        assert_eq!(check.asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn close_waits_then_cuts() {
        let ps = pubsub();
        let h = hub(&ps, 0);
        let addr = serve(&h).await;
        // A polite client: reads, sees 1001, answers with its own close (tungstenite does).
        let mut polite = connect(addr, "user=u1").await;
        wait_sockets(&h, 1).await;
        let closing = {
            let h = h.clone();
            tokio::spawn(async move { h.close(Duration::from_secs(5)).await })
        };
        let (code, reason) = next_close(&mut polite).await;
        assert_eq!((code, reason.as_str()), (1001, "server shutting down"));
        // Let the client finish its half of the handshake.
        while polite.next().await.is_some_and(|m| m.is_ok()) {}
        assert!(closing.await.unwrap().is_ok());
        assert_eq!(h.open_sockets(), 0);

        // New sockets are accepted and closed with 1001.
        let mut late = connect(addr, "user=u1").await;
        let (code, _) = next_close(&mut late).await;
        assert_eq!(code, close_code::GOING_AWAY);
        // A second close is a no-op.
        assert!(h.close(Duration::from_millis(10)).await.is_ok());
    }

    #[tokio::test]
    async fn close_cuts_a_client_that_never_answers() {
        let ps = pubsub();
        let h = hub(&ps, 0);
        let addr = serve(&h).await;
        // Never polled: it neither reads the close frame nor answers it.
        let _mute = connect(addr, "user=u1").await;
        wait_sockets(&h, 1).await;
        let started = std::time::Instant::now();
        let res = h.close(Duration::from_millis(300)).await;
        assert!(
            matches!(res, Err(RealtimeError::ShutdownTimeout(1))),
            "{res:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(3));
        wait_sockets(&h, 0).await;
    }
}
