//! The public compat endpoints (XAP-30, XAP-36): ping, time, exchangeInfo, depth, klines,
//! premiumIndex and fundingRate. Read from the projected tables (FUT-13) and the risk service's
//! feeds, so any API process answers.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Request, State};
use chrono::Duration;
use rust_decimal::Decimal;
use serde_json::{Value, json};

use super::error::Fail;
use super::params::Params;
use super::shape::{fixed, fixed_dec, ms};
use super::{Compat, Reply};
use crate::app::data::{self, LevelRow};
use crate::domain::{Market, MarketStatus};

/// `GET /fapi/v1/ping`
pub async fn ping() -> Reply {
    Ok(Json(json!({})))
}

/// `GET /fapi/v1/time`
pub async fn time(State(c): State<Arc<Compat>>) -> Reply {
    Ok(Json(json!({ "serverTime": ms(c.cases.clock().now()) })))
}

fn symbol_param(p: &Params) -> Result<String, Fail> {
    Ok(p.req("symbol")?.to_ascii_uppercase())
}

fn symbol_entry(m: &Market) -> Value {
    let band = Decimal::from(m.price_band_bps) / Decimal::from(10_000);
    let mmr = Decimal::from(m.mmr_bps()) / Decimal::from(100);
    json!({
        "symbol": m.symbol,
        "pair": format!("{}{}", m.base_code, m.settle_code),
        "contractType": "PERPETUAL",
        "deliveryDate": 4_133_404_800_000_i64,
        "onboardDate": 0,
        "status": if m.status == MarketStatus::Trading { "TRADING" } else { "BREAK" },
        "maintMarginPercent": mmr.normalize().to_string(),
        "requiredMarginPercent": (Decimal::from(100) / Decimal::from(m.max_leverage().max(1))).round_dp(4).normalize().to_string(),
        "baseAsset": m.base_code,
        "quoteAsset": m.settle_code,
        "marginAsset": m.settle_code,
        "pricePrecision": m.tick_size.normalize().scale(),
        "quantityPrecision": m.step_size.normalize().scale(),
        "baseAssetPrecision": m.step_size.normalize().scale(),
        "quotePrecision": m.settle_scale,
        "underlyingType": "COIN",
        "triggerProtect": "0.1000",
        "liquidationFee": "0.00000000",
        "marketTakeBound": fixed_dec(Decimal::from(m.market_max_slippage_bps) / Decimal::from(10_000)),
        "orderTypes": ["LIMIT", "MARKET"],
        "timeInForce": ["GTC", "IOC", "FOK", "GTX"],
        "filters": [
            { "filterType": "PRICE_FILTER", "minPrice": fixed_dec(m.tick_size),
              "maxPrice": "0.00000000", "tickSize": fixed_dec(m.tick_size) },
            { "filterType": "LOT_SIZE", "minQty": fixed_dec(m.step_size),
              "maxQty": "9000000000.00000000", "stepSize": fixed_dec(m.step_size) },
            { "filterType": "MARKET_LOT_SIZE", "minQty": fixed_dec(m.step_size),
              "maxQty": "9000000000.00000000", "stepSize": fixed_dec(m.step_size) },
            { "filterType": "MAX_NUM_ORDERS", "limit": 200 },
            { "filterType": "MIN_NOTIONAL", "notional": fixed_dec(m.min_notional) },
            { "filterType": "PERCENT_PRICE", "multiplierUp": fixed_dec(Decimal::ONE + band),
              "multiplierDown": fixed_dec((Decimal::ONE - band).max(Decimal::ZERO)),
              "multiplierDecimal": "4" },
        ],
    })
}

/// `GET /fapi/v1/exchangeInfo`
pub async fn exchange_info(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    Compat::open(req).await?;
    let markets = data::markets(&c.cases).await?;
    Ok(Json(json!({
        "timezone": "UTC",
        "serverTime": ms(c.cases.clock().now()),
        "futuresType": "U_MARGINED",
        "rateLimits": [
            { "rateLimitType": "REQUEST_WEIGHT", "interval": "SECOND", "intervalNum": 1, "limit": 20 },
            { "rateLimitType": "ORDERS", "interval": "SECOND", "intervalNum": 1, "limit": 50 },
        ],
        "exchangeFilters": [],
        "assets": [],
        "symbols": markets.iter().map(symbol_entry).collect::<Vec<_>>(),
    })))
}

fn level(r: &LevelRow) -> [String; 2] {
    [fixed(&r.price), fixed(&r.quantity)]
}

/// `GET /fapi/v1/depth`: the aggregated resting orders; `limit` 1..=1000, default 500.
pub async fn depth(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    let symbol = symbol_param(&call.params)?;
    let limit = call.params.limit(500, 1000)?;
    data::market(&c.cases, &symbol).await?;
    let bids = data::depth_side(&c.cases, &symbol, "buy", limit).await?;
    let asks = data::depth_side(&c.cases, &symbol, "sell", limit).await?;
    let id = data::last_update_id(&c.cases).await?;
    let now = ms(c.cases.clock().now());
    Ok(Json(json!({
        "lastUpdateId": id,
        "E": now,
        "T": now,
        "bids": bids.iter().map(level).collect::<Vec<_>>(),
        "asks": asks.iter().map(level).collect::<Vec<_>>(),
    })))
}

fn interval_seconds(interval: &str) -> Option<i64> {
    let (n, unit) = interval.split_at(interval.len().checked_sub(1)?);
    let n: i64 = n.parse().ok()?;
    let unit = match unit {
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        "w" => 604_800,
        "M" => 2_592_000,
        _ => return None,
    };
    let ok = matches!(
        (n, unit),
        (1 | 3 | 5 | 15 | 30, 60)
            | (1 | 2 | 4 | 6 | 8 | 12, 3600)
            | (1 | 3, 86_400)
            | (1, 604_800 | 2_592_000)
    );
    ok.then_some(n * unit)
}

/// `GET /fapi/v1/klines`: candles built from the trades; `limit` 1..=1500, default 500.
pub async fn klines(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    let p = &call.params;
    let symbol = symbol_param(p)?;
    let seconds = interval_seconds(p.req("interval")?).ok_or_else(|| Fail::illegal("interval"))?;
    let limit = p.limit(500, 1500)?;
    data::market(&c.cases, &symbol).await?;
    let rows = data::candles(
        &c.cases,
        &symbol,
        seconds,
        p.time("startTime")?,
        p.time("endTime")?,
        limit,
    )
    .await?;
    let out: Vec<Value> = rows
        .iter()
        .map(|k| {
            json!([
                ms(k.open_at),
                fixed(&k.open),
                fixed(&k.high),
                fixed(&k.low),
                fixed(&k.close),
                fixed(&k.volume),
                ms(k.open_at + Duration::seconds(seconds)) - 1,
                fixed(&k.quote_volume),
                k.trades,
                "0.00000000",
                "0.00000000",
                "0",
            ])
        })
        .collect();
    Ok(Json(Value::Array(out)))
}

async fn premium_of(c: &Compat, market: &Market) -> Result<Value, Fail> {
    let mark = data::mark(&c.cases, market).await?;
    let funding = c
        .cases
        .list_futures_funding_rates(&market.symbol, 20)
        .await?;
    let last_rate = funding
        .rates
        .iter()
        .find_map(|r| r.rate.clone())
        .unwrap_or_else(|| "0".to_owned());
    let mark = fixed(mark.as_deref().unwrap_or("0"));
    Ok(json!({
        "symbol": market.symbol,
        "markPrice": mark,
        // v1 has one price source: the index is the mark (RSK-8)
        "indexPrice": mark,
        "estimatedSettlePrice": mark,
        "lastFundingRate": fixed(&last_rate),
        "interestRate": "0.00010000",
        "nextFundingTime": funding.next_funding_time,
        "time": ms(c.cases.clock().now()),
    }))
}

/// `GET /fapi/v1/premiumIndex`: one `symbol`, or every market.
pub async fn premium_index(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    if let Some(symbol) = call.params.get("symbol") {
        let market = data::market(&c.cases, &symbol.to_ascii_uppercase()).await?;
        return Ok(Json(premium_of(&c, &market).await?));
    }
    let mut out = Vec::new();
    for market in data::markets(&c.cases).await? {
        out.push(premium_of(&c, &market).await?);
    }
    Ok(Json(Value::Array(out)))
}

/// `GET /fapi/v1/fundingRate`: the funding history of `symbol`, oldest first; `limit` 1..=1000,
/// default 100. Times without a rate (skipped, RSK-32) are left out.
pub async fn funding_rate(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    let p = &call.params;
    let symbol = symbol_param(p)?;
    let limit = usize::try_from(p.limit(100, 1000)?).unwrap_or(100);
    let (from, to) = (p.int("startTime")?, p.int("endTime")?);
    let market = data::market(&c.cases, &symbol).await?;
    let history = c.cases.list_futures_funding_rates(&symbol, limit).await?;
    let mut out: Vec<Value> = history
        .rates
        .iter()
        .filter(|r| {
            from.is_none_or(|t| r.funding_time >= t) && to.is_none_or(|t| r.funding_time <= t)
        })
        .filter_map(|r| {
            let rate = r.rate.as_deref()?;
            Some(json!({
                "symbol": market.symbol,
                "fundingRate": format!("{:.8}", rate.parse::<Decimal>().unwrap_or_default().round_dp(8)),
                "fundingTime": r.funding_time,
                "markPrice": r.mark_ticks.map_or_else(
                    || "0.00000000".to_owned(),
                    |t| fixed_dec(market.price(t)),
                ),
            }))
        })
        .collect();
    out.reverse();
    Ok(Json(Value::Array(out)))
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`the_futures_compat_public_endpoints_answer_their_shapes`, OXB-15.37, XAP-30).
