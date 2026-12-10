//! The signed compat endpoints (XAP-30): new, query and cancel order, openOrders, allOrders,
//! myTrades and account, on the same use cases as the native operations.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Request, State};
use oxb_kernel_http::RequestContext;
use oxb_mod_apikeys_port::{ApiKeyScope, RateClass};
use serde_json::{Value, json};
use uuid::Uuid;

use super::error::Fail;
use super::shape::{self, fixed, ms};
use super::{Call, Compat, Reply};
use crate::app::data::{self, OrderScope};
use crate::app::{PlaceSpotOrderInput, SpotOrder};
use crate::domain::{OrderRequest, OrderType, Side, TimeInForce};

fn symbol_of(call: &Call) -> Result<String, Fail> {
    Ok(call.params.req("symbol")?.to_ascii_uppercase())
}

fn side_of(text: &str) -> Result<Side, Fail> {
    match text.to_ascii_uppercase().as_str() {
        "BUY" => Ok(Side::Buy),
        "SELL" => Ok(Side::Sell),
        _ => Err(Fail::illegal("side")),
    }
}

/// `POST /api/v3/order`: LIMIT, LIMIT_MAKER and MARKET (by `quantity`, or `quoteOrderQty` for a
/// buy).
pub async fn new_order(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Order, ApiKeyScope::Trade)
        .await?;
    let p = &call.params;
    let symbol = symbol_of(&call)?;
    let side = side_of(p.req("side")?)?;
    let kind = p.req("type")?.to_ascii_uppercase();
    let (order_type, time_in_force) = match kind.as_str() {
        "LIMIT" => {
            let tif = match p.get("timeInForce").map(str::to_ascii_uppercase).as_deref() {
                None | Some("GTC") => TimeInForce::Gtc,
                Some("IOC") => TimeInForce::Ioc,
                Some("FOK") => TimeInForce::Fok,
                Some(_) => return Err(Fail::illegal("timeInForce")),
            };
            (OrderType::Limit, Some(tif))
        }
        "LIMIT_MAKER" => (OrderType::Limit, Some(TimeInForce::PostOnly)),
        "MARKET" => (OrderType::Market, None),
        _ => {
            return Err(Fail::new(400, -1116, "Invalid orderType."));
        }
    };
    let price = p.decimal("price")?;
    if order_type == OrderType::Limit && price.is_none() {
        return Err(Fail::missing("price"));
    }
    let quantity = p.decimal("quantity")?;
    let quote_quantity = p.decimal("quoteOrderQty")?;
    if quantity.is_none() && quote_quantity.is_none() {
        return Err(Fail::missing("quantity"));
    }
    let client_order_id = p.get("newClientOrderId").map(str::to_owned);
    let member_id = call.member()?;
    let out = c
        .cases
        .place_spot_order(PlaceSpotOrderInput {
            member_id,
            symbol,
            request: OrderRequest {
                side,
                order_type,
                time_in_force,
                price,
                quantity,
                quote_quantity,
            },
            client_order_id,
            // a repeat of a client order id is refused by the open-order index (XAP-2 is the
            // native keying); each compat call is its own request
            idempotency_key: format!("compat:{}", Uuid::now_v7()),
        })
        .await?;
    let mut body = shape::order(&out.order);
    body["transactTime"] = json!(ms(out.order.updated_at));
    body["fills"] = json!([]);
    Ok(Json(body))
}

/// The member's order named by `orderId` or `origClientOrderId` of the call.
async fn find(c: &Compat, call: &Call, symbol: &str) -> Result<Option<SpotOrder>, Fail> {
    let member = call.member()?;
    let row = if let Some(id) = call.params.int("orderId")? {
        data::order(&c.cases, member, id).await?
    } else if let Some(cid) = call.params.get("origClientOrderId") {
        data::order_by_client_id(&c.cases, member, symbol, cid).await?
    } else {
        return Err(Fail::new(
            400,
            -1102,
            "Mandatory parameter 'orderId' or 'origClientOrderId' was not sent, was empty/null, or malformed.",
        ));
    };
    Ok(row.filter(|r| r.symbol == symbol).map(SpotOrder::from))
}

/// `GET /api/v3/order`
pub async fn query_order(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let symbol = symbol_of(&call)?;
    let order = find(&c, &call, &symbol)
        .await?
        .ok_or_else(|| Fail::new(400, -2013, "Order does not exist."))?;
    Ok(Json(shape::order(&order)))
}

/// `DELETE /api/v3/order`
pub async fn cancel_order(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Order, ApiKeyScope::Trade)
        .await?;
    let symbol = symbol_of(&call)?;
    let order = find(&c, &call, &symbol)
        .await?
        .ok_or_else(|| Fail::new(400, -2011, "Unknown order sent."))?;
    let done = c.cases.cancel_spot_order(call.member()?, order.id).await?;
    let mut body = shape::order(&done.order);
    body["origClientOrderId"] = json!(shape::client_id(&done.order));
    Ok(Json(body))
}

/// `GET /api/v3/openOrders`: of one `symbol` or of all, newest first.
pub async fn open_orders(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let symbol = call.params.get("symbol").map(str::to_ascii_uppercase);
    let rows = data::orders(
        &c.cases,
        call.member()?,
        symbol.as_deref(),
        OrderScope::Open,
        500,
    )
    .await?;
    let out: Vec<Value> = rows
        .into_iter()
        .map(|r| shape::order(&SpotOrder::from(r)))
        .collect();
    Ok(Json(Value::Array(out)))
}

/// `GET /api/v3/allOrders`: of one `symbol`, oldest first from `orderId`; `limit` 1..=1000,
/// default 500.
pub async fn all_orders(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let p = &call.params;
    let symbol = symbol_of(&call)?;
    let (from, to) = (p.time("startTime")?, p.time("endTime")?);
    let rows = data::all_orders(
        &c.cases,
        call.member()?,
        &symbol,
        p.int("orderId")?,
        p.limit(500, 1000)?,
    )
    .await?;
    let out: Vec<Value> = rows
        .into_iter()
        .filter(|r| from.is_none_or(|t| r.created_at >= t) && to.is_none_or(|t| r.created_at <= t))
        .map(|r| shape::order(&SpotOrder::from(r)))
        .collect();
    Ok(Json(Value::Array(out)))
}

/// `GET /api/v3/myTrades`: the member's fills of `symbol`, oldest first.
pub async fn my_trades(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let p = &call.params;
    let symbol = symbol_of(&call)?;
    let (from, to, from_id) = (p.time("startTime")?, p.time("endTime")?, p.int("fromId")?);
    let mut rows = data::trades(&c.cases, call.member()?, &symbol, p.limit(500, 1000)?).await?;
    rows.reverse();
    let codes = c.wallet.asset_codes().await?;
    let out: Vec<Value> = rows
        .into_iter()
        .filter(|t| {
            from.is_none_or(|x| t.created_at >= x)
                && to.is_none_or(|x| t.created_at <= x)
                && from_id.is_none_or(|x| t.id >= x)
        })
        .map(|t| {
            json!({
                "symbol": t.symbol,
                "id": t.id,
                "orderId": t.order_id,
                "orderListId": -1,
                "price": fixed(&t.price),
                "qty": fixed(&t.quantity),
                "quoteQty": fixed(&t.quote_quantity),
                "commission": fixed(&t.fee),
                "commissionAsset": codes.get(&t.fee_asset_id).cloned().unwrap_or_default(),
                "time": ms(t.created_at),
                "isBuyer": t.side == "buy",
                "isMaker": t.is_maker,
                "isBestMatch": true,
            })
        })
        .collect();
    Ok(Json(Value::Array(out)))
}

/// `GET /api/v3/account`: the commissions and the balances of the spot wallet.
pub async fn account(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let balances = c.wallet.balances(call.member()?).await?;
    let out: Vec<Value> = balances
        .iter()
        .map(|b| json!({ "asset": b.asset, "free": fixed(&b.free), "locked": fixed(&b.locked) }))
        .collect();
    Ok(Json(json!({
        "makerCommission": 10,
        "takerCommission": 10,
        "buyerCommission": 0,
        "sellerCommission": 0,
        "commissionRates": {
            "maker": "0.00100000", "taker": "0.00100000", "buyer": "0.00000000", "seller": "0.00000000",
        },
        "canTrade": true,
        "canWithdraw": true,
        "canDeposit": true,
        "brokered": false,
        "requireSelfTradePrevention": false,
        "updateTime": ms(c.cases.clock().now()),
        "accountType": "SPOT",
        "balances": out,
        "permissions": ["SPOT"],
    })))
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`the_spot_compat_signed_endpoints_answer_their_shapes`, OXB-15.37, XAP-30).
