//! The user data stream (XAP-31, XAP-36): `POST/PUT/DELETE /fapi/v1/listenKey` manage a listen key
//! valid 60 minutes, and `GET /fapi/ws/<listenKey>` pushes `ORDER_TRADE_UPDATE`, `ACCOUNT_UPDATE`
//! and `MARGIN_CALL` to its member. The socket follows the projected tables: it polls the member's
//! orders and positions changed since it opened, so any API process serves it.

use std::collections::{BTreeSet, HashMap};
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
use crate::app::{FuturesOrder, FuturesPosition};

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
/// (XAP-35, XAP-37); `PUT` and `DELETE` only reach a key of the same member.
pub async fn listen_key(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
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

/// The margin ratio from which a position gets a `MARGIN_CALL` (XAP-36): 0.8 of the liquidation
/// level of 1 (RSK-13).
const MARGIN_CALL_RATIO: Decimal = Decimal::from_parts(8, 0, 0, false, 1);

async fn run(c: Arc<Compat>, key: String, member: Uuid, mut ws: WebSocket) {
    let mut state = Socket {
        orders_at: c.cases.clock().now(),
        positions_at: c.cases.clock().now(),
        seen: HashMap::new(),
        called: BTreeSet::new(),
        tick: 0,
    };
    let mut interval = tokio::time::interval(POLL);
    loop {
        tokio::select! {
            incoming = ws.recv() => match incoming {
                None | Some(Err(_) | Ok(Message::Close(_))) => return,
                Some(Ok(_)) => {} // pings are answered by the library; other frames are ignored
            },
            _ = interval.tick() => {
                state.tick = state.tick.wrapping_add(1);
                match step(&c, &key, member, &mut state, &mut ws).await {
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
                        tracing::warn!(error = %e, "compat futures stream: closed");
                        return;
                    }
                }
            }
        }
    }
}

/// What one socket carries between polls.
struct Socket {
    orders_at: DateTime<Utc>,
    positions_at: DateTime<Utc>,
    seen: HashMap<i64, Seen>,
    /// Symbols that got a `MARGIN_CALL` and are still above the ratio.
    called: BTreeSet<String>,
    tick: u32,
}

type Closed = Box<dyn std::error::Error + Send + Sync>;

async fn send(ws: &mut WebSocket, frame: Value) -> Result<(), Closed> {
    ws.send(Message::Text(frame.to_string().into())).await?;
    Ok(())
}

/// One poll: the close reason once the key ended or the consent went stale.
async fn step(
    c: &Compat,
    key: &str,
    member: Uuid,
    st: &mut Socket,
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
    let rows = q::orders_changed(&c.cases, member, st.orders_at).await?;
    for order in rows {
        st.orders_at = st.orders_at.max(order.updated_at);
        let frame = order_trade_update(&order, &mut st.seen, now);
        send(ws, frame).await?;
    }
    let positions = q::positions_changed(&c.cases, member, st.positions_at).await?;
    if !positions.is_empty() {
        st.positions_at = positions
            .iter()
            .map(|p| p.updated_at)
            .fold(st.positions_at, DateTime::max);
        send(ws, account_update(&positions, now)).await?;
    }
    // the mark moves without a change of the position: look every 5 s
    if st.tick.is_multiple_of(10) {
        let open = q::positions(&c.cases, member, None).await?;
        let settle = settle_codes(c, &open).await?;
        let (calling, calm): (Vec<_>, Vec<_>) = open
            .iter()
            .partition(|p| p.direction != "flat" && ratio(p) >= MARGIN_CALL_RATIO);
        for p in &calm {
            st.called.remove(&p.symbol);
        }
        let fresh: Vec<&FuturesPosition> = calling
            .into_iter()
            .filter(|p| st.called.insert(p.symbol.clone()))
            .collect();
        if !fresh.is_empty() {
            send(ws, margin_call(&fresh, &settle, now)).await?;
        }
    }
    Ok(None)
}

/// The settle asset code of each position's market.
async fn settle_codes(
    c: &Compat,
    positions: &[FuturesPosition],
) -> Result<HashMap<String, String>, Closed> {
    let mut out = HashMap::new();
    for p in positions {
        if !out.contains_key(&p.symbol) {
            let m = q::market(&c.cases, &p.symbol).await?;
            out.insert(p.symbol.clone(), m.settle_code);
        }
    }
    Ok(out)
}

fn dec(text: &str) -> Decimal {
    text.parse().unwrap_or_default()
}

fn ratio(p: &FuturesPosition) -> Decimal {
    p.margin_ratio.as_deref().map(dec).unwrap_or_default()
}

/// The `ORDER_TRADE_UPDATE` of an order that changed; `seen` holds what was reported before.
fn order_trade_update(
    o: &FuturesOrder,
    seen: &mut HashMap<i64, Seen>,
    now: DateTime<Utc>,
) -> Value {
    let executed = dec(&o.executed_quantity);
    let quote = dec(&o.cumulative_quote_quantity);
    let (prev_exec, prev_quote) = seen
        .get(&o.id)
        .map_or((Decimal::ZERO, Decimal::ZERO), |s| (s.executed, s.quote));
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
        "e": "ORDER_TRADE_UPDATE",
        "E": ms(now),
        "T": ms(o.updated_at),
        "o": {
            "s": o.symbol,
            "c": shape::client_id(o),
            "S": o.side.to_uppercase(),
            "o": shape::order_type(o),
            "f": shape::tif(o),
            "q": shape::fixed(&o.quantity),
            "p": shape::fixed(o.price.as_deref().unwrap_or("0")),
            "ap": shape::fixed_dec(shape::avg_price(o)),
            "sp": shape::stop_price(o),
            "x": exec_type,
            "X": shape::status(o.status),
            "i": o.id,
            "l": shape::fixed_dec(last_qty),
            "z": shape::fixed(&o.executed_quantity),
            "L": shape::fixed_dec(last_price),
            "N": Value::Null,
            "n": "0",
            "T": ms(o.updated_at),
            "t": -1,
            "b": "0",
            "a": "0",
            "m": false,
            "R": o.reduce_only,
            "wt": shape::working_type(o),
            "ot": shape::order_type(o),
            "ps": o.position_side.as_compat(),
            "cp": o.close_position,
            "rp": "0",
            "pP": false,
            "si": 0,
            "ss": 0,
        },
    })
}

/// The compat margin type of a position and its isolated wallet (none for a cross one, RSK-51).
fn margin_of(p: &FuturesPosition) -> (&'static str, String) {
    if p.margin_type == crate::domain::MarginType::Cross.as_api() {
        ("cross", shape::fixed("0"))
    } else {
        ("isolated", shape::fixed(&p.margin))
    }
}

fn position_entry(p: &FuturesPosition) -> Value {
    let sign = if p.direction == "short" { "-" } else { "" };
    let (mt, iw) = margin_of(p);
    json!({
        "s": p.symbol,
        "pa": format!("{sign}{}", shape::fixed(&p.quantity)),
        "ep": shape::fixed(p.entry_price.as_deref().unwrap_or("0")),
        "bep": shape::fixed(p.entry_price.as_deref().unwrap_or("0")),
        "cr": shape::fixed(&p.realized_pnl),
        "up": shape::fixed(p.unrealized_pnl.as_deref().unwrap_or("0")),
        "mt": mt,
        "iw": iw,
        "ps": p.position_side.as_compat(),
    })
}

/// The `ACCOUNT_UPDATE` of positions that changed (`m` is `ORDER`); the wallet balances are not in
/// the frame (XAP-36).
fn account_update(positions: &[FuturesPosition], now: DateTime<Utc>) -> Value {
    json!({
        "e": "ACCOUNT_UPDATE",
        "E": ms(now),
        "T": ms(now),
        "a": {
            "m": "ORDER",
            "B": [],
            "P": positions.iter().map(position_entry).collect::<Vec<_>>(),
        },
    })
}

/// The `MARGIN_CALL` of positions whose margin ratio reached [`MARGIN_CALL_RATIO`].
fn margin_call(
    positions: &[&FuturesPosition],
    settle: &HashMap<String, String>,
    now: DateTime<Utc>,
) -> Value {
    json!({
        "e": "MARGIN_CALL",
        "E": ms(now),
        "cw": "0.00000000",
        "p": positions.iter().map(|p| json!({
            "s": p.symbol,
            "ps": p.position_side.as_compat(),
            "pa": format!("{}{}", if p.direction == "short" { "-" } else { "" }, shape::fixed(&p.quantity)),
            "mt": margin_of(p).0,
            "iw": margin_of(p).1,
            "mp": shape::fixed(p.mark_price.as_deref().unwrap_or("0")),
            "up": shape::fixed(p.unrealized_pnl.as_deref().unwrap_or("0")),
            "mm": shape::fixed(p.maintenance_margin.as_deref().unwrap_or("0")),
            "ma": settle.get(&p.symbol).cloned().unwrap_or_default(),
        })).collect::<Vec<_>>(),
    })
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`the_futures_compat_signed_endpoints_and_user_stream`, OXB-15.37, XAP-31).
