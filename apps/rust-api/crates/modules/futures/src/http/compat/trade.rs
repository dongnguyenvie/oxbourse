//! The signed compat endpoints (XAP-30, XAP-36): new, query and cancel order, openOrders,
//! allOrders, userTrades, positionRisk, leverage, marginType, positionSide/dual and
//! leverageBracket, on the same use cases as the native operations.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Request, State};
use oxb_kernel_http::RequestContext;
use oxb_mod_apikeys_port::{ApiKeyScope, RateClass};
use rust_decimal::prelude::ToPrimitive;
use serde_json::{Value, json};
use uuid::Uuid;

use super::error::Fail;
use super::shape::{self, fixed, ms};
use super::{Call, Compat, Reply};
use crate::app::data::{self, OrderScope};
use crate::app::{
    FuturesOrder, PlaceFuturesOrderInput, SetFuturesLeverageInput, SetFuturesMarginTypeInput,
    SetFuturesPositionModeInput,
};
use crate::domain::{
    MarginType, Market, OrderRequest, OrderType, PositionSide, Side, TimeInForce, WorkingType,
    order_side_for_mode,
};

/// The notional cap the answers carry for an unbounded bracket (RSK-6).
const NOTIONAL_CAP: i64 = 9_007_199_254_740_991;

/// The largest notional at `leverage` on `market` (RSK-50), as the decimal string the answers
/// carry.
fn max_notional_value(market: &Market, leverage: u32) -> String {
    market.max_notional(leverage).map_or_else(
        || NOTIONAL_CAP.to_string(),
        |cap| market.amount(cap).to_string(),
    )
}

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

/// The `positionSide` of an order in the member's mode (RSK-53): absent or `BOTH` in one-way
/// mode, `LONG` or `SHORT` in hedge mode (`-4061` otherwise); `reduceOnly` is not sent in hedge
/// mode (`-1106`).
fn position_side(call: &Call, dual_side: bool) -> Result<Option<PositionSide>, Fail> {
    let asked = match call
        .params
        .get("positionSide")
        .map(str::to_ascii_uppercase)
        .as_deref()
    {
        None => None,
        Some("BOTH") => Some(PositionSide::Both),
        Some("LONG") => Some(PositionSide::Long),
        Some("SHORT") => Some(PositionSide::Short),
        Some(_) => return Err(Fail::illegal("positionSide")),
    };
    if order_side_for_mode(dual_side, asked).is_none() {
        return Err(Fail::new(
            400,
            -4061,
            "Order's position side does not match user's setting.",
        ));
    }
    if dual_side && call.params.get("reduceOnly").is_some() {
        return Err(Fail::new(
            400,
            -1106,
            "Parameter 'reduceOnly' sent when not required.",
        ));
    }
    Ok(asked)
}

fn success() -> Value {
    json!({ "code": 200, "msg": "success" })
}

fn flag(call: &Call, name: &str) -> Result<bool, Fail> {
    match call.params.get(name) {
        None => Ok(false),
        Some(v) if v.eq_ignore_ascii_case("true") => Ok(true),
        Some(v) if v.eq_ignore_ascii_case("false") => Ok(false),
        Some(_) => Err(Fail::illegal(name)),
    }
}

fn time_in_force(call: &Call) -> Result<TimeInForce, Fail> {
    match call
        .params
        .get("timeInForce")
        .map(str::to_ascii_uppercase)
        .as_deref()
    {
        None | Some("GTC") => Ok(TimeInForce::Gtc),
        Some("IOC") => Ok(TimeInForce::Ioc),
        Some("FOK") => Ok(TimeInForce::Fok),
        Some("GTX") => Ok(TimeInForce::PostOnly),
        Some(_) => Err(Fail::illegal("timeInForce")),
    }
}

/// `POST /fapi/v1/order` (XAP-37): `LIMIT` (`GTC`, `IOC`, `FOK`, `GTX` post-only), `MARKET`,
/// `STOP` (stop-limit), `STOP_MARKET` (with `closePosition=true`: a stop-loss on the position,
/// FUT-8) and `TAKE_PROFIT_MARKET`, with `stopPrice` and `workingType` (`MARK_PRICE`, default
/// `CONTRACT_PRICE` = the last price); one-way, optionally `reduceOnly`, or in hedge mode with
/// `positionSide` `LONG` / `SHORT` (RSK-53). `TAKE_PROFIT` (a limit take-profit) is not taken:
/// TP/SL fire as market orders (FUT-8).
pub async fn new_order(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Order, ApiKeyScope::Trade)
        .await?;
    let dual_side = c
        .cases
        .get_futures_position_mode(call.member()?)
        .await?
        .dual_side_position;
    let asked_side = position_side(&call, dual_side)?;
    let p = &call.params;
    let symbol = symbol_of(&call)?;
    let side = side_of(p.req("side")?)?;
    let close_position = flag(&call, "closePosition")?;
    let (order_type, time_in_force) = match p.req("type")?.to_ascii_uppercase().as_str() {
        "LIMIT" => (OrderType::Limit, Some(time_in_force(&call)?)),
        "MARKET" => (OrderType::Market, None),
        "STOP" => (OrderType::StopLimit, Some(time_in_force(&call)?)),
        "STOP_MARKET" if close_position => (OrderType::StopLoss, None),
        "STOP_MARKET" => (OrderType::StopMarket, None),
        "TAKE_PROFIT_MARKET" => (OrderType::TakeProfit, None),
        _ => return Err(Fail::new(400, -1116, "Invalid orderType.")),
    };
    let price = p.decimal("price")?;
    if matches!(order_type, OrderType::Limit | OrderType::StopLimit) && price.is_none() {
        return Err(Fail::missing("price"));
    }
    let stop_price = p.decimal("stopPrice")?;
    if order_type.is_conditional() && stop_price.is_none() {
        return Err(Fail::missing("stopPrice"));
    }
    let working_type = match p.get("workingType").map(str::to_ascii_uppercase).as_deref() {
        _ if !order_type.is_conditional() => None,
        None | Some("CONTRACT_PRICE") => Some(WorkingType::Last),
        Some("MARK_PRICE") => Some(WorkingType::Mark),
        Some(_) => return Err(Fail::illegal("workingType")),
    };
    let quantity = p.decimal("quantity")?;
    if quantity.is_none() && !close_position {
        return Err(Fail::missing("quantity"));
    }
    let out = c
        .cases
        .place_futures_order_on(
            PlaceFuturesOrderInput {
                member_id: call.member()?,
                symbol,
                request: OrderRequest {
                    side,
                    order_type,
                    time_in_force,
                    price,
                    quantity: if close_position { None } else { quantity },
                    reduce_only: flag(&call, "reduceOnly")?,
                    stop_price,
                    working_type,
                    close_position,
                    take_profit_price: None,
                    stop_loss_price: None,
                },
                client_order_id: p.get("newClientOrderId").map(str::to_owned),
                // each compat call is its own request; a repeated open `newClientOrderId` is
                // refused by the open-order index
                idempotency_key: format!("compat:{}", Uuid::now_v7()),
            },
            asked_side,
        )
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
/// profit and the position side of each (RSK-53; ADL reductions included, RSK-52).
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
                "positionSide": t.position_side.as_compat(),
                "buyer": t.side == "buy",
                "maker": t.is_maker,
            })
        })
        .collect();
    Ok(Json(Value::Array(out)))
}

/// `GET /fapi/v1/positionRisk`: the member's positions at the mark, of one `symbol` or of all,
/// with the margin type (RSK-51: a cross position has no isolated margin) and the ADL queue
/// quintile as `adlQuantile` (RSK-52).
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
    let markets = data::markets(&c.cases).await?;
    let out: Vec<Value> = rows
        .iter()
        .map(|p| {
            let max_notional = markets.iter().find(|m| m.symbol == p.symbol).map_or_else(
                || NOTIONAL_CAP.to_string(),
                |m| max_notional_value(m, p.leverage),
            );
            let sign = if p.direction == "short" { "-" } else { "" };
            let signed = |v: &str| format!("{sign}{}", fixed(v));
            let cross = p.margin_type == MarginType::Cross.as_api();
            let isolated = if cross { fixed("0") } else { fixed(&p.margin) };
            json!({
                "symbol": p.symbol,
                "positionAmt": signed(&p.quantity),
                "entryPrice": fixed(p.entry_price.as_deref().unwrap_or("0")),
                "breakEvenPrice": fixed(p.entry_price.as_deref().unwrap_or("0")),
                "markPrice": fixed(p.mark_price.as_deref().unwrap_or("0")),
                "unRealizedProfit": fixed(p.unrealized_pnl.as_deref().unwrap_or("0")),
                "liquidationPrice": fixed(p.liquidation_price.as_deref().unwrap_or("0")),
                "leverage": p.leverage.to_string(),
                "maxNotionalValue": max_notional,
                "marginType": if cross { "cross" } else { "isolated" },
                "isolatedMargin": isolated,
                "isAutoAddMargin": "false",
                "positionSide": p.position_side.as_compat(),
                "notional": signed(p.notional.as_deref().unwrap_or("0")),
                "isolatedWallet": isolated,
                "adlQuantile": p.adl_quintile,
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
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Trade)
        .await?;
    let symbol = symbol_of(&call)?;
    let leverage = call
        .params
        .int("leverage")?
        .ok_or_else(|| Fail::missing("leverage"))?;
    let leverage = u32::try_from(leverage).map_err(|_| Fail::illegal("leverage"))?;
    let market = data::market(&c.cases, &symbol).await?;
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
        "maxNotionalValue": max_notional_value(&market, position.leverage),
    })))
}

/// `POST /fapi/v1/marginType`: sets the member's margin type on `symbol` (RSK-51): `ISOLATED` or
/// `CROSSED`; the type the member has answers the same, a change with a position or an open order
/// on the symbol is `-4048` (`MARGIN_TYPE_LOCKED`).
pub async fn margin_type(State(c): State<Arc<Compat>>, ctx: RequestContext, req: Request) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Trade)
        .await?;
    let symbol = symbol_of(&call)?;
    let margin_type = match call.params.req("marginType")?.to_ascii_uppercase().as_str() {
        "ISOLATED" => MarginType::Isolated,
        "CROSSED" | "CROSS" => MarginType::Cross,
        _ => return Err(Fail::illegal("marginType")),
    };
    c.cases
        .set_futures_margin_type(SetFuturesMarginTypeInput {
            member_id: call.member()?,
            symbol,
            margin_type,
        })
        .await?;
    Ok(Json(success()))
}

/// `GET /fapi/v1/positionSide/dual`: the member's position mode (RSK-53).
pub async fn position_mode(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Read)
        .await?;
    let mode = c.cases.get_futures_position_mode(call.member()?).await?;
    Ok(Json(json!({ "dualSidePosition": mode.dual_side_position })))
}

/// `POST /fapi/v1/positionSide/dual`: sets the member's position mode (RSK-53); the mode the
/// member is in is a no-op, a change with an open position or order is refused with `-4068`.
pub async fn set_position_mode(
    State(c): State<Arc<Compat>>,
    ctx: RequestContext,
    req: Request,
) -> Reply {
    let call = c
        .signed(&ctx, req, RateClass::Other, ApiKeyScope::Trade)
        .await?;
    let dual_side_position = match call
        .params
        .req("dualSidePosition")?
        .to_ascii_lowercase()
        .as_str()
    {
        "false" => false,
        "true" => true,
        _ => return Err(Fail::illegal("dualSidePosition")),
    };
    c.cases
        .set_futures_position_mode(SetFuturesPositionModeInput {
            member_id: call.member()?,
            dual_side_position,
        })
        .await
        .map_err(|e| {
            if e.status() == 422 || e.code() == oxb_kernel_core::codes::VALIDATION_FAILED {
                Fail::new(
                    400,
                    -4068,
                    "Position side cannot be changed if there exists position or open order.",
                )
            } else {
                e.into()
            }
        })?;
    Ok(Json(success()))
}

/// `GET /fapi/v1/leverageBracket`: the tier table of each market (RSK-6, RSK-50), of one
/// `symbol` or of all.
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
            let brackets: Vec<Value> = m
                .tiers()
                .iter()
                .map(|t| {
                    let number = |d: rust_decimal::Decimal| json!(d.to_f64().unwrap_or_default());
                    let cap: Value = t
                        .bracket
                        .notional_cap
                        .map_or_else(|| json!(NOTIONAL_CAP), |cap| number(m.amount(cap)));
                    json!({
                        "bracket": t.number,
                        "initialLeverage": t.bracket.max_leverage,
                        "notionalCap": cap,
                        "notionalFloor": number(m.amount(t.notional_floor)),
                        "maintMarginRatio": shape::fixed_dec(
                            rust_decimal::Decimal::from(t.bracket.mmr_bps)
                                / rust_decimal::Decimal::from(10_000)
                        ),
                        "cum": number(m.maintenance_amount(t.maintenance_amount_bps)),
                    })
                })
                .collect();
            json!({
                "symbol": m.symbol,
                "notionalCoef": 1.0,
                "brackets": brackets,
            })
        })
        .collect();
    Ok(Json(Value::Array(out)))
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`the_futures_compat_signed_endpoints_and_user_stream`, OXB-15.37, XAP-30).
