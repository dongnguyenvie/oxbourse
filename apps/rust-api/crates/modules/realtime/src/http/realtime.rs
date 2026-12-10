//! `realtime`: `GET /v1/realtime`, the member WebSocket.

use std::sync::Arc;

use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use oxb_infra_realtime::Member;
use oxb_infra_realtime::upgrade::{bearer_token, move_protocol_token};
use oxb_kernel_http::{HttpResult, RequestContext};
use oxb_mod_realtime_port::{Event, Schemas};
use utoipa::openapi::path::Operation;
use utoipa::openapi::schema::OneOfBuilder;
use utoipa::openapi::{Content, OpenApi, RefOr, ResponseBuilder};

use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/realtime",
    operation_id = "realtime",
    tag = "realtime",
    summary = "Realtime events (WebSocket)",
    description = "Upgrades to a WebSocket that pushes the member's events. Without credentials the socket is anonymous: it may subscribe to the public market streams only (no member events), is counted per client IP (default 4 per IP and 10000 in all per process, `REALTIME_ANON_MAX_PER_IP` / `REALTIME_ANON_MAX_TOTAL`) and the next one closes with `4029`; an invalid token is still `401`, never an anonymous socket, and a member who has not accepted the current Terms and Privacy gets `403` `CONSENT_REQUIRED`. Authenticate with the `Authorization: Bearer <access token>` header or, from a browser, by offering the subprotocols `oxb.realtime.v1` and `bearer.<access token>` (`Sec-WebSocket-Protocol`); the server selects `oxb.realtime.v1`. The token is never read from the query string. The server pings every 30 s. Every frame is a JSON envelope `{ type, data }` (the oneOf of the 101 response); events go to the member's own connections, other devices included. The session and the consent are re-checked on every ping. Close codes: `1001` the server is shutting down (reconnect); `4001` the session ended (sign-out, revocation, ban, suspension, an expired token or a new Terms or Privacy version to accept: refresh the token or sign out, never reconnect blindly); `4008` the client was too slow (reconnect and refetch); `4029` the member has too many open sockets (default 10); `1011` the server lost the socket's subscription (reconnect with backoff and refetch). Public market streams (`trades.<symbol>`, `depth.<symbol>`, `ticker.<symbol>`, `candles.<symbol>.<interval>` (candles of the market's trades), `candles.index.<symbol>.<interval>` (candles of the index price), `index.<symbol>`, `mark.<symbol>`): send `{ op: \"subscribe\" | \"unsubscribe\", streams, id? }` as a text frame; the reply is `subscribed` / `unsubscribed` `{ id, streams }` or `streamError` `{ id, code: STREAM_UNKNOWN | TOO_MANY_STREAMS, streams }` (at most 64 streams per socket), then each stream frame is `{ type: <stream>, data }`. Each socket has a bounded send queue (1024 frames): depth, ticker, candles, index and mark keep only their newest pending frame; trades drop oldest-first and a `gap` frame `{ stream, dropped }` tells the client to refetch; a queue full for 5 s, or a member event that finds it full, closes with `4008`. Any other text frame and any binary frame close with `1003`, a frame above 4 KiB with `1009`.",
    security(("memberBearer" = []), ()),
    responses(
        (status = 101, description = "Switching protocols; then one of these frames at a time"),
        (status = 401, description = "Credentials offered but invalid", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 403, description = "CONSENT_REQUIRED: the member has not accepted the current Terms and Privacy", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
    )
)]
pub(super) async fn realtime(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    mut headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> HttpResult<Response> {
    // The token offered as a subprotocol moves into Authorization, so the member guard reads it
    // (a request that has an Authorization header keeps it).
    move_protocol_token(&mut headers);
    let authorization = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    // No credentials: an anonymous socket that reads public streams only (XAP-20). A bad token is
    // still a 401, never a silent downgrade.
    if authorization.is_none() {
        let ws = match ws {
            Ok(ws) => ws,
            Err(rejection) => return Ok(rejection.into_response()),
        };
        return Ok(cases.hub.upgrade_anonymous(ws, &headers, ctx.client.ip));
    }
    let me = cases.guards.member(authorization).await?;
    cases.guards.require_consent(&me).await?;
    let ws = match ws {
        Ok(ws) => ws,
        Err(rejection) => return Ok(rejection.into_response()),
    };
    let member = Member {
        user_id: me.user_id,
        session_id: me.session_id,
        token: bearer_token(&headers),
    };
    Ok(cases.hub.upgrade(ws, &headers, member))
}

/// Documents the events: the 101 response is a oneOf of their frames, the schemas join the
/// components.
pub(super) fn document_events(doc: &mut OpenApi, events: &[Event]) {
    let mut schemas: Schemas = Vec::new();
    let refs: Vec<RefOr<_>> = events.iter().map(|e| e.register(&mut schemas)).collect();
    let components = doc.components.get_or_insert_with(Default::default);
    for (name, schema) in schemas {
        components.schemas.entry(name).or_insert(schema);
    }
    let mut one_of = OneOfBuilder::new();
    for r in refs {
        one_of = one_of.item(r);
    }
    let Some(op) = doc
        .paths
        .paths
        .get_mut("/realtime")
        .and_then(|p| p.get.as_mut())
    else {
        return;
    };
    set_101(op, one_of.build());
}

fn set_101(op: &mut Operation, one_of: utoipa::openapi::schema::OneOf) {
    let response = ResponseBuilder::new()
        .description("Switching protocols; then one of these frames at a time")
        .content(
            "application/json",
            Content::new(Some(RefOr::T(utoipa::openapi::Schema::OneOf(one_of)))),
        )
        .build();
    op.responses
        .responses
        .insert("101".to_owned(), RefOr::T(response));
}
