//! The axum upgrade helper and the subprotocol token.
//!
//! A browser cannot set headers on a WebSocket, so it offers its access token as a subprotocol:
//! `Sec-WebSocket-Protocol: oxb.realtime.v1, bearer.<access token>` (ENG-37: never the query
//! string). The route runs [`move_protocol_token`] before the member guard, so the guard reads a
//! plain `Authorization: Bearer` header; the hub then selects [`crate::SUBPROTOCOL`], so the token
//! is never echoed back.
//!
//! ```ignore
//! async fn realtime(ws: WebSocketUpgrade, headers: HeaderMap, member: AuthMember) -> Response {
//!     hub.upgrade(ws, &headers, Member { user_id, session_id, token: bearer_token(&headers) })
//! }
//! ```

use std::sync::Arc;

use axum::extract::ws::WebSocketUpgrade;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::hub::Who;
use crate::{Hub, MAX_INBOUND_MESSAGE, Member, READ_BUFFER, SUBPROTOCOL, WRITE_BUFFER};

/// Marks the access token offered as a subprotocol (`bearer.<access token>`).
pub const TOKEN_PROTOCOL_PREFIX: &str = "bearer.";

/// The access token offered in `Sec-WebSocket-Protocol`, if any.
pub fn token_from_protocols(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::SEC_WEBSOCKET_PROTOCOL)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(|p| p.trim().strip_prefix(TOKEN_PROTOCOL_PREFIX))
        .find(|t| !t.is_empty())
        .map(str::to_owned)
}

/// Moves a token offered as a subprotocol into `Authorization: Bearer`, so the member guard reads
/// it; a request that has an `Authorization` header keeps it.
pub fn move_protocol_token(headers: &mut HeaderMap) {
    if headers.contains_key(header::AUTHORIZATION) {
        return;
    }
    if let Some(token) = token_from_protocols(headers)
        && let Ok(v) = HeaderValue::from_str(&format!("Bearer {token}"))
    {
        headers.insert(header::AUTHORIZATION, v);
    }
}

/// The bearer token of an authenticated upgrade request (for [`Member::token`]).
pub fn bearer_token(headers: &HeaderMap) -> Option<String> {
    const PREFIX: &str = "bearer ";
    let h = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    if h.len() <= PREFIX.len() || !h[..PREFIX.len()].eq_ignore_ascii_case(PREFIX) {
        return None;
    }
    let t = h[PREFIX.len()..].trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// Lowercase host (with port) of an origin URL such as `https://app.example.com`.
pub(crate) fn origin_host(origin: &str) -> Option<String> {
    let (_, rest) = origin.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

impl Hub {
    /// `true` when a browser `Origin` may open a socket: no `Origin` (native clients), the API's
    /// own host, or a host of [`crate::HubConfig::allowed_origins`].
    pub fn origin_allowed(&self, headers: &HeaderMap) -> bool {
        let Some(origin) = headers.get(header::ORIGIN) else {
            return true;
        };
        let Some(host) = origin.to_str().ok().and_then(origin_host) else {
            return false;
        };
        let own = headers
            .get(header::HOST)
            .and_then(|h| h.to_str().ok())
            .is_some_and(|h| h.eq_ignore_ascii_case(&host));
        own || self.origin_hosts.contains(&host)
    }

    /// Upgrades a member-authenticated request and serves the socket until the client leaves, its
    /// session ends or the hub closes: 403 for a foreign origin; a socket above the per-member cap
    /// or after [`Hub::close`] is accepted and closed with 4029 / 1001 so the client sees the code.
    /// The socket gets small buffers ([`READ_BUFFER`], [`WRITE_BUFFER`]) and refuses inbound
    /// frames above [`MAX_INBOUND_MESSAGE`].
    pub fn upgrade(
        self: &Arc<Self>,
        ws: WebSocketUpgrade,
        headers: &HeaderMap,
        member: Member,
    ) -> Response {
        if !self.origin_allowed(headers) {
            return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
        }
        self.accept(ws, Who::Member(member))
    }

    /// Upgrades an anonymous request (no credentials): the socket reads public streams only
    /// (XAP-20) and is counted per `ip` (the next one past the per-IP or total cap is accepted and
    /// closed with 4029).
    pub fn upgrade_anonymous(
        self: &Arc<Self>,
        ws: WebSocketUpgrade,
        headers: &HeaderMap,
        ip: String,
    ) -> Response {
        if !self.origin_allowed(headers) {
            return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
        }
        self.accept(ws, Who::Anonymous(ip))
    }

    fn accept(self: &Arc<Self>, ws: WebSocketUpgrade, who: Who) -> Response {
        let hub = self.clone();
        ws.protocols([SUBPROTOCOL])
            .read_buffer_size(READ_BUFFER)
            .write_buffer_size(WRITE_BUFFER)
            .max_message_size(MAX_INBOUND_MESSAGE)
            .max_frame_size(MAX_INBOUND_MESSAGE)
            .on_failed_upgrade(|e| tracing::warn!(error = %e, "realtime: upgrade failed"))
            .on_upgrade(move |socket| hub.serve(socket, who))
    }
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue, header};

    use super::{bearer_token, move_protocol_token, token_from_protocols};
    use crate::testutil::*;
    use crate::{Hub, HubConfig, SUBPROTOCOL};

    fn protocols(values: &[&str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in values {
            h.append(
                header::SEC_WEBSOCKET_PROTOCOL,
                HeaderValue::from_str(v).unwrap(),
            );
        }
        h
    }

    #[test]
    fn token_from_protocols_cases() {
        assert_eq!(token_from_protocols(&HeaderMap::new()), None);
        assert_eq!(token_from_protocols(&protocols(&["oxb.realtime.v1"])), None);
        assert_eq!(
            token_from_protocols(&protocols(&["oxb.realtime.v1, bearer.abc.def"])),
            Some("abc.def".into())
        );
        // Across header values and in either order.
        assert_eq!(
            token_from_protocols(&protocols(&["bearer.t1", "oxb.realtime.v1"])),
            Some("t1".into())
        );
        assert_eq!(
            token_from_protocols(&protocols(&["oxb.realtime.v1", "chat, bearer.t2"])),
            Some("t2".into())
        );
        // An empty token is no token; the next one counts.
        assert_eq!(
            token_from_protocols(&protocols(&["bearer.", "bearer.t3"])),
            Some("t3".into())
        );
        assert_eq!(token_from_protocols(&protocols(&["bearer."])), None);
        // The prefix is case sensitive.
        assert_eq!(token_from_protocols(&protocols(&["Bearer.t"])), None);
    }

    #[test]
    fn move_protocol_token_keeps_existing_header() {
        let mut h = protocols(&["oxb.realtime.v1, bearer.tok"]);
        move_protocol_token(&mut h);
        assert_eq!(h[header::AUTHORIZATION], "Bearer tok");
        assert_eq!(bearer_token(&h), Some("tok".into()));

        let mut h = protocols(&["bearer.tok"]);
        h.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer real"),
        );
        move_protocol_token(&mut h);
        assert_eq!(h[header::AUTHORIZATION], "Bearer real");

        let mut h = protocols(&["oxb.realtime.v1"]);
        move_protocol_token(&mut h);
        assert!(!h.contains_key(header::AUTHORIZATION));
    }

    #[test]
    fn bearer_token_cases() {
        let with = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::AUTHORIZATION, HeaderValue::from_str(v).unwrap());
            h
        };
        assert_eq!(bearer_token(&with("bearer x")), Some("x".into()));
        assert_eq!(bearer_token(&with("BEARER  x ")), Some("x".into()));
        assert_eq!(bearer_token(&with("Bearer ")), None);
        assert_eq!(bearer_token(&with("Basic x")), None);
        assert_eq!(bearer_token(&HeaderMap::new()), None);
    }

    #[test]
    fn origin_rules() {
        let hub = Hub::new(
            pubsub(),
            HubConfig {
                max_sockets_per_member: 0,
                allowed_origins: vec![
                    "https://App.Example.com".into(),
                    "http://localhost:3001/".into(),
                ],
                ..HubConfig::default()
            },
        );
        let req = |origin: Option<&str>, host: Option<&str>| {
            let mut h = HeaderMap::new();
            if let Some(o) = origin {
                h.insert(header::ORIGIN, HeaderValue::from_str(o).unwrap());
            }
            if let Some(o) = host {
                h.insert(header::HOST, HeaderValue::from_str(o).unwrap());
            }
            h
        };
        // No Origin: a native client.
        assert!(hub.origin_allowed(&req(None, Some("api.example.com"))));
        // The API's own host.
        assert!(hub.origin_allowed(&req(
            Some("https://api.example.com"),
            Some("api.example.com")
        )));
        // A configured host (case insensitive, with a port).
        assert!(hub.origin_allowed(&req(
            Some("https://app.example.com"),
            Some("api.example.com")
        )));
        assert!(hub.origin_allowed(&req(Some("http://localhost:3001"), Some("api.example.com"))));
        // Another host, another port, the literal `null`, junk.
        assert!(!hub.origin_allowed(&req(
            Some("https://evil.example.org"),
            Some("api.example.com")
        )));
        assert!(!hub.origin_allowed(&req(Some("http://localhost:9999"), Some("api.example.com"))));
        assert!(!hub.origin_allowed(&req(Some("null"), Some("api.example.com"))));
        assert!(!hub.origin_allowed(&req(Some("not a url"), None)));
    }

    #[tokio::test]
    async fn upgrade_selects_subprotocol() {
        let hub = hub(&pubsub(), 0);
        let addr = serve(&hub).await;
        let (_ws, res) = try_connect(
            addr,
            "user=u1",
            Some("oxb.realtime.v1, bearer.secret-token"),
            None,
        )
        .await
        .unwrap();
        // Only the fixed protocol is selected: the token is never echoed.
        assert_eq!(res.headers()["sec-websocket-protocol"], SUBPROTOCOL);
        assert!(!format!("{:?}", res.headers()).contains("secret-token"));
    }

    #[tokio::test]
    async fn foreign_origin_is_403() {
        let hub = hub(&pubsub(), 0);
        let addr = serve(&hub).await;
        let err = try_connect(addr, "user=u1", None, Some("https://evil.example.org"))
            .await
            .unwrap_err();
        match err {
            tokio_tungstenite::tungstenite::Error::Http(res) => assert_eq!(res.status(), 403),
            other => panic!("{other:?}"),
        }
        assert_eq!(hub.open_sockets(), 0);
    }
}
