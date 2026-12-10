//! `oxb_infra_realtime`: the WebSocket hub (RB-1 Design: own code over `oxb_infra_pubsub`;
//! ENG-36..38).
//!
//! One endpoint (`GET /v1/realtime`, mounted by the realtime module) pushes events to signed-in
//! members. Every text frame is a JSON envelope `{ "type", "data" }` ([`Envelope`]). A member's
//! sockets receive what is sent to the member ([`Sender::send_to_user`]) and to the rooms the
//! member joined ([`Sender::send_to_room`], [`Sender::join`]). Fan-out, join / leave and close
//! requests travel through pub/sub on the topics `realtime:user:<id>` and `realtime:room:<room>`
//! as `Frame` JSON, so a member connected to any API process (on a shared `PUBSUB_DRIVER`)
//! gets the event.
//!
//! Public market streams (MKD-20, XAP-20, [`streams`]): a client subscribes with a text frame
//! `{ "op": "subscribe" | "unsubscribe", "streams": [..], "id"? }` ([`ClientRequest`]) and gets
//! `subscribed` / `unsubscribed` or `streamError` back; each process subscribes to a stream's
//! pub/sub topic once and fans its frames out to its sockets. Every socket has one bounded send
//! queue ([`outbox`], MKD-21): conflated streams keep their newest frame, trades drop oldest-first
//! with a `gap` frame, a queue full for `WS_SLOW_MS` or an event that finds it full closes the
//! socket with 4008.
//!
//! Close codes ([`close_code`], ENG-37, ENG-590): 1001 on shutdown, 4001 when the session behind the
//! socket ended (sign-out, revocation, ban, suspension, expired token; re-checked on every ping
//! through [`SessionCheck`]), 4008 when the client is too slow (MKD-21), 4029 above the
//! per-member socket cap; 1003 / 1009 when a client sends a binary frame or a text frame that is
//! not a [`ClientRequest`] / one above [`MAX_INBOUND_MESSAGE`], 1011 when a subscription fails
//! or is lost.
//!
//! Wiring: build a [`Hub`] from the pub/sub component and [`HubConfig`], hand it to modules as
//! `Arc<dyn Sender>` / `Arc<dyn Closer>`, plug the auth module's [`SessionCheck`] with
//! [`Hub::set_session_check`], serve upgrades with [`Hub::upgrade`] (see [`upgrade`] for the
//! subprotocol token), and call [`Hub::close`] with the shutdown budget.

#![deny(missing_docs)]
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

mod hub;
mod outbox;
pub mod streams;
#[cfg(test)]
mod testutil;
pub mod upgrade;

pub use hub::{DEFAULT_PING_EVERY, Hub, HubConfig, Member};
pub use streams::{MAX_STREAMS_PER_SOCKET, StreamClass, StreamSender, stream_class};

/// Subprotocol the hub selects when the client offers it (browsers offer it beside their token,
/// see [`upgrade::TOKEN_PROTOCOL_PREFIX`]); `core/api/realtime.ts` relies on it.
pub const SUBPROTOCOL: &str = "oxb.realtime.v1";

/// Default cap of open sockets per member on one process (`REALTIME_MAX_SOCKETS_PER_MEMBER`).
pub const DEFAULT_MAX_SOCKETS_PER_MEMBER: usize = 10;

/// Default cap of anonymous sockets per client IP on one process (`REALTIME_ANON_MAX_PER_IP`, XAP-20).
pub const DEFAULT_MAX_ANON_PER_IP: usize = 4;

/// Default cap of anonymous sockets in all on one process (`REALTIME_ANON_MAX_TOTAL`, XAP-20).
pub const DEFAULT_MAX_ANON_TOTAL: usize = 10_000;

/// Default bound of a socket's send queue in frames (`WS_CLIENT_QUEUE`, MKD-21).
pub const DEFAULT_CLIENT_QUEUE: usize = 1024;

/// Default time a socket's send queue may stay full before it closes with 4008 (`WS_SLOW_MS`,
/// MKD-21).
pub const DEFAULT_SLOW_AFTER: std::time::Duration = std::time::Duration::from_secs(5);

/// The frame type of a trade gap notice: `{ stream, dropped }` (MKD-21).
pub const GAP_EVENT: &str = "gap";
/// The frame type of a subscribe reply to a [`ClientRequest`]: `{ id?, streams }`.
pub const SUBSCRIBED_EVENT: &str = "subscribed";
/// The frame type of an unsubscribe reply: `{ id?, streams }`.
pub const UNSUBSCRIBED_EVENT: &str = "unsubscribed";
/// The frame type of a refused stream: `{ id?, code, streams }`.
pub const STREAM_ERROR_EVENT: &str = "streamError";

/// `streamError` codes.
pub mod stream_error {
    /// A name is not a public stream ([`crate::stream_class`]); nothing was subscribed.
    pub const STREAM_UNKNOWN: &str = "STREAM_UNKNOWN";
    /// The socket would hold more than [`crate::MAX_STREAMS_PER_SOCKET`] streams; nothing was
    /// subscribed.
    pub const TOO_MANY_STREAMS: &str = "TOO_MANY_STREAMS";
}

/// Largest frame or message a client may send (bytes): control frames and [`ClientRequest`]s;
/// anything larger is refused before it is buffered and closes the socket with
/// [`close_code::MESSAGE_TOO_BIG`].
pub const MAX_INBOUND_MESSAGE: usize = 4 * 1024;

/// Per-socket read buffer (bytes): sized for control frames, not tungstenite's 128 KiB default,
/// so an idle socket costs a few KiB.
pub const READ_BUFFER: usize = 4 * 1024;

/// Per-socket write buffer target (bytes): small envelopes are written as they come, a larger one
/// grows the buffer only while it is written.
pub const WRITE_BUFFER: usize = 16 * 1024;

/// WebSocket close codes the hub sends (ENG-37; application range 4000..4999).
pub mod close_code {
    /// Normal closure (the client left).
    pub const NORMAL: u16 = 1000;
    /// Going away: the server shuts down; the client reconnects.
    pub const GOING_AWAY: u16 = 1001;
    /// The client sent a binary frame or a text frame that is not a [`crate::ClientRequest`].
    pub const UNSUPPORTED_DATA: u16 = 1003;
    /// The client sent a frame or message above [`crate::MAX_INBOUND_MESSAGE`].
    pub const MESSAGE_TOO_BIG: u16 = 1009;
    /// Internal error (subscribe failed, or the pub/sub lost the socket's subscription): the
    /// client reconnects with backoff and refetches.
    pub const INTERNAL: u16 = 1011;
    /// Sign-out, revocation, ban, suspension or an expired token: the client refreshes its token
    /// or signs out; it never reconnects blindly.
    pub const SESSION_ENDED: u16 = 4001;
    /// The client did not keep up (MKD-21): an event found its queue full, or the queue stayed
    /// full for `WS_SLOW_MS`. Reconnect and refetch.
    pub const TOO_SLOW: u16 = 4008;
    /// The member already has the maximum number of sockets open.
    pub const TOO_MANY_SOCKETS: u16 = 4029;
}

/// Realtime failure.
#[derive(Debug, thiserror::Error)]
pub enum RealtimeError {
    /// The payload could not be encoded as JSON.
    #[error("realtime: encode: {0}")]
    Encode(#[from] serde_json::Error),
    /// The pub/sub component failed.
    #[error("realtime: {0}")]
    PubSub(#[from] oxb_infra_pubsub::PubSubError),
    /// Not a public stream name ([`stream_class`]).
    #[error("realtime: unknown stream {0:?}")]
    UnknownStream(String),
    /// [`Hub::close`] ran out of budget; the sockets left were cut.
    #[error("realtime: {0} socket(s) cut at the shutdown deadline")]
    ShutdownTimeout(usize),
}

/// Result of this crate's fallible operations.
pub type Result<T> = std::result::Result<T, RealtimeError>;

/// One frame sent to a client: `type` names the event (e.g. `match.created`); the payload shapes
/// are documented as OpenAPI components by the modules that send them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    /// Kind.
    #[serde(rename = "type")]
    pub kind: String,
    /// Data.
    pub data: serde_json::Value,
}

impl Envelope {
    /// Encodes `data` under `kind`.
    pub fn new(kind: impl Into<String>, data: &impl Serialize) -> Result<Self> {
        Ok(Self {
            kind: kind.into(),
            data: serde_json::to_value(data)?,
        })
    }
}

/// What modules use to push events.
#[allow(
    clippy::double_must_use,
    reason = "false positive of async_trait on a method that returns a Result"
)]
#[async_trait]
pub trait Sender: Send + Sync {
    /// Delivers to every open socket of the member, on every process.
    async fn send_to_user(&self, user_id: &str, envelope: &Envelope) -> Result<()>;
    /// Delivers to every socket that joined `room`, on every process.
    async fn send_to_room(&self, room: &str, envelope: &Envelope) -> Result<()>;
    /// Adds the member's current sockets (on every process) to `room`.
    async fn join(&self, user_id: &str, room: &str) -> Result<()>;
    /// Removes the member's sockets from `room`.
    async fn leave(&self, user_id: &str, room: &str) -> Result<()>;
}

/// Ends the sockets of a member (ENG-37), on every process.
#[allow(
    clippy::double_must_use,
    reason = "false positive of async_trait on a method that returns a Result"
)]
#[async_trait]
pub trait Closer: Send + Sync {
    /// Closes every socket of the member with `code` ([`close_code::SESSION_ENDED`] on sign-out,
    /// revocation, ban or suspension).
    async fn close_user(&self, user_id: &str, code: u16, reason: &str) -> Result<()>;
    /// Closes only the sockets of one session (sign-out of one device).
    async fn close_session(
        &self,
        user_id: &str,
        session_id: &str,
        code: u16,
        reason: &str,
    ) -> Result<()>;
}

/// What a client may send: subscribe to or unsubscribe from public streams (MKD-20).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientRequest {
    /// Subscribe or unsubscribe.
    pub op: ClientOp,
    /// The stream names the operation applies to.
    pub streams: Vec<String>,
    /// Echoed in the reply.
    #[serde(default)]
    pub id: Option<u64>,
}

/// The operation of a [`ClientRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClientOp {
    /// Join the streams.
    Subscribe,
    /// Leave the streams.
    Unsubscribe,
}

/// Re-checks the session behind a socket's access token on every ping (ENG-37); the auth module
/// answers it. `false` closes the socket with [`close_code::SESSION_ENDED`].
#[async_trait]
pub trait SessionCheck: Send + Sync {
    /// Whether the token is still valid.
    async fn still_valid(&self, token: &str) -> bool;
}

/// What travels on pub/sub: an envelope for the
/// clients, or a join / leave / close instruction for the sockets of a member.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Frame {
    #[serde(rename = "e", default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<Envelope>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub join: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub leave: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close: Option<CloseRequest>,
    /// With `close`: limits it to the sockets of this session.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub session: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CloseRequest {
    pub code: u16,
    pub reason: String,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{CloseRequest, Envelope, Frame};

    #[test]
    fn envelope_json_shape() {
        let e = Envelope::new("match.created", &json!({ "id": "m1", "n": 2 })).unwrap();
        // `type` and `data`, nothing else.
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            json!({ "type": "match.created", "data": { "id": "m1", "n": 2 } })
        );
        let back: Envelope = serde_json::from_str(r#"{"type":"a","data":null}"#).unwrap();
        assert_eq!(back.kind, "a");
        assert!(back.data.is_null());
    }

    #[test]
    fn frame_json_matches_go() {
        // Only the field that is set is written.
        let e = Envelope::new("t", &json!(1)).unwrap();
        let f = Frame {
            envelope: Some(e.clone()),
            ..Frame::default()
        };
        assert_eq!(
            serde_json::to_value(&f).unwrap(),
            json!({ "e": { "type": "t", "data": 1 } })
        );
        let join = Frame {
            join: "room-1".into(),
            ..Frame::default()
        };
        assert_eq!(
            serde_json::to_string(&join).unwrap(),
            r#"{"join":"room-1"}"#
        );
        let leave = Frame {
            leave: "room-1".into(),
            ..Frame::default()
        };
        assert_eq!(
            serde_json::to_string(&leave).unwrap(),
            r#"{"leave":"room-1"}"#
        );
        let close = Frame {
            close: Some(CloseRequest {
                code: 4001,
                reason: "bye".into(),
            }),
            session: "s9".into(),
            ..Frame::default()
        };
        assert_eq!(
            serde_json::to_value(&close).unwrap(),
            json!({ "close": { "code": 4001, "reason": "bye" }, "session": "s9" })
        );
        // Frames parse back, with absent fields defaulted.
        let go = r#"{"e":{"type":"t","data":{"k":1}},"session":"s"}"#;
        let f: Frame = serde_json::from_str(go).unwrap();
        assert_eq!(f.envelope.unwrap().kind, "t");
        assert_eq!(f.session, "s");
        assert!(f.join.is_empty() && f.leave.is_empty() && f.close.is_none());
        let f: Frame = serde_json::from_str(r#"{"close":{"code":1001,"reason":""}}"#).unwrap();
        assert_eq!(f.close.unwrap().code, 1001);
    }
}
