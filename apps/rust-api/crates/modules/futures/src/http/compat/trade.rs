//! The signed compat endpoints (XAP-30, XAP-36): new, query and cancel order, openOrders,
//! allOrders, userTrades, positionRisk, leverage, marginType, positionSide/dual and
//! leverageBracket, on the same use cases as the native operations.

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
use crate::app::{FuturesOrder, PlaceFuturesOrderInput, SetFuturesLeverageInput};
use crate::domain::{OrderRequest, OrderType, Side, TimeInForce};

/// The notional cap the bracket answers carry: v1 has one bracket without a cap (RSK-6).
const NOTIONAL_CAP: &str = "9007199254740991";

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

/// One-way mode only (FUT-2): `positionSide` is absent or `BOTH`.
fn one_way(call: &Call) -> Result<(), Fail> {
    match call
        .params
        .get("positionSide")
        .map(str::to_ascii_uppercase)
        .as_deref()
    {
        None | Some("BOTH") => Ok(()),
        Some(_) => Err(Fail::new(
            400,
            -4061,
            "Order's position side does not match user's setting.",
        )),
    }
}

fn success() -> Value {
    json!({ "code": 200, "msg": "success" })
}

/// `POST /fapi/v1/order`: LIMIT (`GTC`, `IOC`, `FOK`, `GTX` post-only) and MARKET, one-way,
/// optionally `reduceOnly`.
pub async fn new_order(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Order, ApiKeyScope::Trade)
        .await?;
    one_way(&call)?;
    let p = &call.params;
    let symbol = symbol_of(&call)?;
    let side = side_of(p.req("side")?)?;
    let (order_type, time_in_force) = match p.req("type")?.to_ascii_uppercase().as_str() {
        "LIMIT" => {
            let tif = match p.get("timeInForce").map(str::to_ascii_uppercase).as_deref() {
                None | Some("GTC") => TimeInForce::Gtc,
                Some("IOC") => TimeInForce::Ioc,
                Some("FOK") => TimeInForce::Fok,
                Some("GTX") => TimeInForce::PostOnly,
                Some(_) => return Err(Fail::illegal("timeInForce")),
            };
            (OrderType::Limit, Some(tif))
        }
        "MARKET" => (OrderType::Market, None),
        _ => return Err(Fail::new(400, -1116, "Invalid orderType.")),
    };
    let price = p.decimal("price")?;
    if order_type == OrderType::Limit && price.is_none() {
        return Err(Fail::missing("price"));
    }
    let quantity = p
        .decimal("quantity")?
        .ok_or_else(|| Fail::missing("quantity"))?;
    let reduce_only = match p.get("reduceOnly") {
        None => false,
        Some(v) if v.eq_ignore_ascii_case("true") => true,
        Some(v) if v.eq_ignore_ascii_case("false") => false,
        Some(_) => return Err(Fail::illegal("reduceOnly")),
    };
    let out = c
        .cases
        .place_futures_order(PlaceFuturesOrderInput {
            member_id: call.member()?,
            symbol,
            request: OrderRequest {
                side,
                order_type,
                time_in_force,
                price,
                quantity,
                reduce_only,
            },
            client_order_id: p.get("newClientOrderId").map(str::to_owned),
            // each compat call is its own request; a repeated open `newClientOrderId` is refused
            // by the open-order index
            idempotency_key: format!("compat:{}", Uuid::now_v7()),
        })
        .await?;
    Ok(Json(shape::order(&out.order)))
}

/// The member's order named by `orderId` or `origClientOrderId` of the call.
async fn find(c: &Compat, call: &Call, symbol: &str) -> Result<Option<FuturesOrder>, Fail> {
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
    Ok(row.filter(|r| r.symbol == symbol))
}

/// `GET /fapi/v1/order`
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

/// `DELETE /fapi/v1/order`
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
    let done = c
        .cases
        .cancel_futures_order(call.member()?, order.id)
        .await?;
    Ok(Json(shape::order(&done.order)))
}

/// `GET /fapi/v1/openOrders`: of one `symbol` or of all, newest first.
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
    Ok(Json(Value::Array(rows.iter().map(shape::order).collect())))
}

/// `GET /fapi/v1/allOrders`: of one `symbol`, oldest first from `orderId`; `limit` 1..=1000,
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
        .iter()
        .filter(|r| from.is_none_or(|t| r.created_at >= t) && to.is_none_or(|t| r.created_at <= t))
        .map(shape::order)
        .collect();
    Ok(Json(Value::Array(out)))
}

/// `GET /fapi/v1/userTrades`: the member's fills of `symbol`, oldest first, with the realized
/// profit of each.
pub async fn user_trades(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let p = &call.params;
    let symbol = symbol_of(&call)?;
    let (from, to, from_id) = (p.time("startTime")?, p.time("endTime")?, p.int("fromId")?);
    let market = data::market(&c.cases, &symbol).await?;
    let mut rows = data::trades(&c.cases, call.member()?, &symbol, p.limit(500, 1000)?).await?;
    rows.reverse();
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
                "side": t.side.to_uppercase(),
                "price": fixed(&t.price),
                "qty": fixed(&t.quantity),
                "quoteQty": fixed(&t.quote_quantity),
                "realizedPnl": fixed(&t.realized_pnl),
                "marginAsset": market.settle_code,
                "commission": fixed(&t.fee),
                "commissionAsset": market.settle_code,
                "time": ms(t.created_at),
                "positionSide": "BOTH",
                "buyer": t.side == "buy",
                "maker": t.is_maker,
            })
        })
        .collect();
    Ok(Json(Value::Array(out)))
}

/// `GET /fapi/v1/positionRisk`: the member's positions at the mark, of one `symbol` or of all.
pub async fn position_risk(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let symbol = call.params.get("symbol").map(str::to_ascii_uppercase);
    let rows = data::positions(&c.cases, call.member()?, symbol.as_deref()).await?;
    let out: Vec<Value> = rows
        .iter()
        .map(|p| {
            let sign = if p.direction == "short" { "-" } else { "" };
            let signed = |v: &str| format!("{sign}{}", fixed(v));
            json!({
                "symbol": p.symbol,
                "positionAmt": signed(&p.quantity),
                "entryPrice": fixed(p.entry_price.as_deref().unwrap_or("0")),
                "breakEvenPrice": fixed(p.entry_price.as_deref().unwrap_or("0")),
                "markPrice": fixed(p.mark_price.as_deref().unwrap_or("0")),
                "unRealizedProfit": fixed(p.unrealized_pnl.as_deref().unwrap_or("0")),
                "liquidationPrice": fixed(p.liquidation_price.as_deref().unwrap_or("0")),
                "leverage": p.leverage.to_string(),
                "maxNotionalValue": NOTIONAL_CAP,
                "marginType": "isolated",
                "isolatedMargin": fixed(&p.margin),
                "isAutoAddMargin": "false",
                "positionSide": "BOTH",
                "notional": signed(p.notional.as_deref().unwrap_or("0")),
                "isolatedWallet": fixed(&p.margin),
                "updateTime": ms(p.updated_at),
            })
        })
        .collect();
    Ok(Json(Value::Array(out)))
}

/// `POST /fapi/v1/leverage`: sets the leverage of `symbol`.
pub async fn set_leverage(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Order, ApiKeyScope::Trade)
        .await?;
    let symbol = symbol_of(&call)?;
    let leverage = call
        .params
        .int("leverage")?
        .ok_or_else(|| Fail::missing("leverage"))?;
    let leverage = u32::try_from(leverage).map_err(|_| Fail::illegal("leverage"))?;
    let position = c
        .cases
        .set_futures_leverage(SetFuturesLeverageInput {
            member_id: call.member()?,
            symbol,
            leverage,
            idempotency_key: format!("compat:{}", Uuid::now_v7()),
        })
        .await?;
    Ok(Json(json!({
        "symbol": position.symbol,
        "leverage": position.leverage,
        "maxNotionalValue": NOTIONAL_CAP,
    })))
}

/// `POST /fapi/v1/marginType`: positions are isolated (FUT-2); `ISOLATED` is accepted as a no-op,
/// `CROSSED` is refused.
pub async fn margin_type(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Order, ApiKeyScope::Trade)
        .await?;
    let symbol = symbol_of(&call)?;
    data::market(&c.cases, &symbol).await?;
    match call.params.req("marginType")?.to_ascii_uppercase().as_str() {
        "ISOLATED" => Ok(Json(success())),
        "CROSSED" | "CROSS" => Err(Fail::new(
            400,
            -4046,
            "Only isolated margin is supported in v1.",
        )),
        _ => Err(Fail::illegal("marginType")),
    }
}

/// `GET /fapi/v1/positionSide/dual`: always one-way (FUT-2).
pub async fn position_mode(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    c.signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    Ok(Json(json!({ "dualSidePosition": false })))
}

/// `POST /fapi/v1/positionSide/dual`: `false` is accepted as a no-op, hedge mode is refused.
pub async fn set_position_mode(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Order, ApiKeyScope::Trade)
        .await?;
    match call
        .params
        .req("dualSidePosition")?
        .to_ascii_lowercase()
        .as_str()
    {
        "false" => Ok(Json(success())),
        "true" => Err(Fail::new(
            400,
            -4059,
            "Only one-way position mode is supported in v1.",
        )),
        _ => Err(Fail::illegal("dualSidePosition")),
    }
}

/// `GET /fapi/v1/leverageBracket`: the single bracket of each market (RSK-6), of one `symbol`
/// or of all.
pub async fn leverage_bracket(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let symbol = call.params.get("symbol").map(str::to_ascii_uppercase);
    let markets = data::markets(&c.cases).await?;
    if let Some(s) = &symbol
        && !markets.iter().any(|m| &m.symbol == s)
    {
        data::market(&c.cases, s).await?;
    }
    let out: Vec<Value> = markets
        .iter()
        .filter(|m| symbol.as_ref().is_none_or(|s| &m.symbol == s))
        .map(|m| {
            json!({
                "symbol": m.symbol,
                "notionalCoef": 1.0,
                "brackets": [{
                    "bracket": 1,
                    "initialLeverage": m.max_leverage,
                    "notionalCap": 9_007_199_254_740_991_i64,
                    "notionalFloor": 0,
                    "maintMarginRatio": shape::fixed_dec(
                        rust_decimal::Decimal::from(m.mmr_bps) / rust_decimal::Decimal::from(10_000)
                    ),
                    "cum": 0.0,
                }],
            })
        })
        .collect();
    Ok(Json(Value::Array(out)))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: compat signed endpoints answer the widespread shapes (XAP-30)"]
    fn signed_endpoints() {}
}
