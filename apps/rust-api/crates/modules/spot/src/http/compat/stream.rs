//! The user data stream (XAP-31): `POST/PUT/DELETE /api/v3/userDataStream` manage a listen key
//! valid 60 minutes, and `GET /ws/<listenKey>` pushes `executionReport` and
//! `outboundAccountPosition` to its member. The socket follows the projected tables: it polls the
//! member's orders changed since it opened and the balances, so any API process serves it.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Request, State};
use axum::http::Method;
use axum::response::Response;
use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_http::{GuardState, MemberPrincipal, RequestContext};
use oxb_mod_apikeys_port::{ApiKeyScope, RateClass};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use uuid::Uuid;

use super::error::Fail;
use super::shape::{self, ms};
use super::{Compat, Reply};
use crate::app::data as q;
use crate::app::{SpotOrder, WalletBalance};

/// How long a listen key lives from its last create or keepalive (XAP-31).
pub const KEY_TTL: chrono::Duration = chrono::Duration::minutes(60);

/// How often a socket looks for changes.
const POLL: Duration = Duration::from_millis(500);

/// Close code for a key that ended: policy violation.
const CLOSE_POLICY: u16 = 1008;

fn new_key() -> String {
    let mut b = [0u8; 32];
    rand::fill(&mut b[..]);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn bad_key() -> Fail {
    Fail::new(400, -1125, "This listenKey does not exist.")
}

/// `POST` creates (or extends the live one), `PUT` keeps alive, `DELETE` closes. Authenticated by
/// the API key header alone with the `TRADE` scope, unsigned as the layout's clients send them
/// (XAP-35); `PUT` and `DELETE` only reach a key of the same member.
pub async fn user_data_stream(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    let method = req.method().clone();
    let scope = ApiKeyScope::Trade;
    if !matches!(method, Method::POST | Method::PUT | Method::DELETE) {
        return Err(Fail::new(405, -1000, "Method not allowed."));
    }
    let call = c.keyed(&ctx, req, RateClass::Other, scope).await?;
    let member = call.member()?;
    let now = c.cases.clock().now();
    let expires = now + KEY_TTL;
    match method {
        Method::POST => {
            q::purge_listen_keys(&c.cases, now).await?;
            if let Some(key) = q::live_listen_key(&c.cases, member, now).await? {
                q::extend_listen_key(&c.cases, &key, member, now, expires).await?;
                return Ok(Json(json!({ "listenKey": key })));
            }
            let key = new_key();
            q::insert_listen_key(&c.cases, &key, member, expires).await?;
            Ok(Json(json!({ "listenKey": key })))
        }
        Method::PUT => {
            let key = call.params.req("listenKey")?;
            if !q::extend_listen_key(&c.cases, key, member, now, expires).await? {
                return Err(bad_key());
            }
            Ok(Json(json!({})))
        }
        _ => {
            let key = call.params.req("listenKey")?;
            if !q::delete_listen_key(&c.cases, key, member).await? {
                return Err(bad_key());
            }
            Ok(Json(json!({})))
        }
    }
}

/// The close reason of a socket whose member no longer holds the current consent (XAP-33).
const CONSENT_REASON: &str =
    "Consent required: accept the current Terms and Privacy to use this API key.";

/// The consent guard for the member of a listen key (ACC-27); the guard reads the member id only.
async fn require_consent(c: &Compat, member: Uuid) -> Result<(), AppError> {
    c.cases
        .guards()
        .require_consent(&MemberPrincipal {
            user_id: member.to_string(),
            session_id: String::new(),
            status: String::new(),
        })
        .await
}

/// `GET /ws/<listenKey>`: the stream of the key's member.
pub async fn socket(
    State(c): State<Arc<Compat>>,
    Path(key): Path<String>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Fail> {
    let (member, _) = q::listen_key_member(&c.cases, &key, c.cases.clock().now())
        .await?
        .ok_or_else(bad_key)?;
    require_consent(&c, member).await?;
    Ok(upgrade.on_upgrade(move |ws| run(c, key, member, ws)))
}

/// What the socket remembers about an order to tell a fill from a status change.
struct Seen {
    executed: Decimal,
    quote: Decimal,
}

async fn run(c: Arc<Compat>, key: String, member: Uuid, mut ws: WebSocket) {
    let clock = c.cases.clock().clone();
    let mut cursor: DateTime<Utc> = clock.now();
    let mut seen: HashMap<i64, Seen> = HashMap::new();
    let mut last_balances: Option<Vec<WalletBalance>> = None;
    let mut tick = 0u32;
    let mut interval = tokio::time::interval(POLL);
    loop {
        tokio::select! {
            incoming = ws.recv() => match incoming {
                None | Some(Err(_) | Ok(Message::Close(_))) => return,
                Some(Ok(_)) => {} // pings are answered by the library; other frames are ignored
            },
            _ = interval.tick() => {
                tick = tick.wrapping_add(1);
                match step(&c, &key, member, &mut cursor, &mut seen, &mut last_balances, tick, &mut ws).await {
                    Ok(None) => {}
                    Ok(Some(reason)) => {
                        let _ = ws
                            .send(Message::Close(Some(CloseFrame {
                                code: CLOSE_POLICY,
                                reason: reason.into(),
                            })))
                            .await;
                        return;
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "compat stream: closed");
                        return;
                    }
                }
            }
        }
    }
}

type Closed = Box<dyn std::error::Error + Send + Sync>;

/// One poll: the close reason once the key ended or the consent went stale.
#[allow(
    clippy::too_many_arguments,
    reason = "the poll loop's state, borrowed from separate locals"
)]
async fn step(
    c: &Compat,
    key: &str,
    member: Uuid,
    cursor: &mut DateTime<Utc>,
    seen: &mut HashMap<i64, Seen>,
    last_balances: &mut Option<Vec<WalletBalance>>,
    tick: u32,
    ws: &mut WebSocket,
) -> Result<Option<&'static str>, Closed> {
    let now = c.cases.clock().now();
    if q::listen_key_member(&c.cases, key, now).await?.is_none() {
        return Ok(Some("listenKey expired"));
    }
    match require_consent(c, member).await {
        Ok(()) => {}
        Err(e) if e.code() == codes::CONSENT_REQUIRED => return Ok(Some(CONSENT_REASON)),
        Err(e) => return Err(e.into()),
    }
    let rows = q::orders_changed(&c.cases, member, *cursor).await?;
    let changed = !rows.is_empty();
    for row in rows {
        *cursor = (*cursor).max(row.updated_at);
        let order = SpotOrder::from(row);
        let report = execution_report(&order, seen, now);
        ws.send(Message::Text(report.to_string().into())).await?;
    }
    // the balances move with orders and with deposits: look on a change and every 10 s
    if changed || tick.is_multiple_of(20) || last_balances.is_none() {
        let balances = c.wallet.balances(member).await?;
        if last_balances.as_ref() != Some(&balances) {
            if last_balances.is_some() {
                let position = account_position(&balances, now);
                ws.send(Message::Text(position.to_string().into())).await?;
            }
            *last_balances = Some(balances);
        }
    }
    Ok(None)
}

fn dec(text: &str) -> Decimal {
    text.parse().unwrap_or_default()
}

/// The `executionReport` of an order that changed; `seen` holds what was reported before.
fn execution_report(o: &SpotOrder, seen: &mut HashMap<i64, Seen>, now: DateTime<Utc>) -> Value {
    let executed = dec(&o.executed_quantity);
    let quote = dec(&o.cumulative_quote_quantity);
    let before = seen.get(&o.id);
    let (prev_exec, prev_quote) =
        before.map_or((Decimal::ZERO, Decimal::ZERO), |s| (s.executed, s.quote));
    let (last_qty, last_quote) = (executed - prev_exec, quote - prev_quote);
    let last_price = if last_qty > Decimal::ZERO {
        last_quote / last_qty
    } else {
        Decimal::ZERO
    };
    let exec_type = if last_qty > Decimal::ZERO {
        "TRADE"
    } else {
        match o.status {
            crate::domain::OrderStatus::Canceled => "CANCELED",
            crate::domain::OrderStatus::Rejected => "REJECTED",
            crate::domain::OrderStatus::Expired => "EXPIRED",
            _ => "NEW",
        }
    };
    seen.insert(o.id, Seen { executed, quote });
    json!({
        "e": "executionReport",
        "E": ms(now),
        "s": o.symbol,
        "c": shape::client_id(o),
        "S": o.side.to_uppercase(),
        "o": shape::order_type(o),
        "f": shape::tif(o),
        "q": shape::fixed(o.quantity.as_deref().unwrap_or("0")),
        "p": shape::fixed(o.price.as_deref().unwrap_or("0")),
        "P": "0.00000000",
        "F": "0.00000000",
        "g": -1,
        "C": "",
        "x": exec_type,
        "X": shape::status(o.status),
        "r": o.reject_reason.clone().unwrap_or_else(|| "NONE".to_owned()),
        "i": o.id,
        "l": shape::fixed_dec(last_qty),
        "z": shape::fixed(&o.executed_quantity),
        "L": shape::fixed_dec(last_price),
        "n": "0",
        "N": Value::Null,
        "T": ms(o.updated_at),
        "t": -1,
        "I": o.id,
        "w": o.status.is_open(),
        "m": false,
        "M": false,
        "O": ms(o.created_at),
        "Z": shape::fixed(&o.cumulative_quote_quantity),
        "Y": shape::fixed_dec(last_quote),
        "Q": shape::fixed(o.quote_quantity.as_deref().unwrap_or("0")),
    })
}

/// The `outboundAccountPosition` event.
fn account_position(balances: &[WalletBalance], now: DateTime<Utc>) -> Value {
    json!({
        "e": "outboundAccountPosition",
        "E": ms(now),
        "u": ms(now),
        "B": balances
            .iter()
            .map(|b| json!({ "a": b.asset, "f": shape::fixed(&b.free), "l": shape::fixed(&b.locked) }))
            .collect::<Vec<_>>(),
    })
}
