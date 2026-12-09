//! The public compat endpoints (XAP-30): ping, time, exchangeInfo, depth, trades, klines and
//! ticker/24hr. Read from the projected tables (SPT-13), so any API process answers.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Request, State};
use chrono::Duration;
use oxb_kernel_core::{AppError, codes};
use rust_decimal::Decimal;
use serde_json::{Value, json};

use super::error::Fail;
use super::shape::{fixed, fixed_dec, ms};
use super::{Compat, Reply};
use crate::app::data::{self, LevelRow};
use crate::app::market_of;
use crate::domain::{Market, MarketStatus};

/// `GET /api/v3/ping`
pub async fn ping() -> Reply {
    Ok(Json(json!({})))
}

/// `GET /api/v3/time`
pub async fn time(State(c): State<Arc<Compat>>) -> Reply {
    Ok(Json(json!({ "serverTime": ms(c.cases.clock().now()) })))
}

fn unknown_symbol() -> Fail {
    AppError::new(400, codes::UNKNOWN_SYMBOL, "Invalid symbol.").into()
}

async fn market(c: &Compat, symbol: &str) -> Result<Market, Fail> {
    let row = data::market(&c.cases, symbol)
        .await?
        .ok_or_else(unknown_symbol)?;
    Ok(market_of(&row)?)
}

fn symbol_param(p: &super::params::Params) -> Result<String, Fail> {
    Ok(p.req("symbol")?.to_ascii_uppercase())
}

fn symbol_entry(m: &Market, codes: &BTreeMap<uuid::Uuid, String>) -> Value {
    let base = codes
        .get(&m.base_asset_id)
        .cloned()
        .unwrap_or_else(|| m.symbol.clone());
    let quote = codes.get(&m.quote_asset_id).cloned().unwrap_or_default();
    let band = Decimal::from(m.price_band_bps) / Decimal::from(10_000);
    json!({
        "symbol": m.symbol,
        "status": if m.status == MarketStatus::Trading { "TRADING" } else { "HALT" },
        "baseAsset": base,
        "baseAssetPrecision": m.base_scale,
        "quoteAsset": quote,
        "quotePrecision": m.quote_scale,
        "quoteAssetPrecision": m.quote_scale,
        "baseCommissionPrecision": m.base_scale,
        "quoteCommissionPrecision": m.quote_scale,
        "orderTypes": ["LIMIT", "LIMIT_MAKER", "MARKET"],
        "icebergAllowed": false,
        "ocoAllowed": false,
        "quoteOrderQtyMarketAllowed": true,
        "allowTrailingStop": false,
        "isSpotTradingAllowed": true,
        "isMarginTradingAllowed": false,
        "filters": [
            { "filterType": "PRICE_FILTER", "minPrice": fixed_dec(m.tick_size),
              "maxPrice": "0.00000000", "tickSize": fixed_dec(m.tick_size) },
            { "filterType": "PERCENT_PRICE", "multiplierUp": fixed_dec(Decimal::ONE + band),
              "multiplierDown": fixed_dec((Decimal::ONE - band).max(Decimal::ZERO)),
              "avgPriceMins": 0 },
            { "filterType": "LOT_SIZE", "minQty": fixed_dec(m.step_size),
              "maxQty": "9000000000.00000000", "stepSize": fixed_dec(m.step_size) },
            { "filterType": "MIN_NOTIONAL", "minNotional": fixed_dec(m.min_notional),
              "applyToMarket": true, "avgPriceMins": 0 },
            { "filterType": "NOTIONAL", "minNotional": fixed_dec(m.min_notional),
              "applyMinToMarket": true, "maxNotional": "9000000000.00000000",
              "applyMaxToMarket": false, "avgPriceMins": 0 },
        ],
        "permissions": ["SPOT"],
    })
}

/// `GET /api/v3/exchangeInfo`, optionally for one `symbol` or a JSON list in `symbols`.
pub async fn exchange_info(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    let wanted: Option<Vec<String>> = match (call.params.get("symbol"), call.params.get("symbols"))
    {
        (Some(s), _) => Some(vec![s.to_ascii_uppercase()]),
        (None, Some(list)) => Some(
            serde_json::from_str::<Vec<String>>(list)
                .map_err(|_| Fail::illegal("symbols"))?
                .into_iter()
                .map(|s| s.to_ascii_uppercase())
                .collect(),
        ),
        (None, None) => None,
    };
    let rows = data::markets(&c.cases).await?;
    let codes = c.wallet.asset_codes().await?;
    let mut symbols = Vec::new();
    for row in &rows {
        if wanted.as_ref().is_some_and(|w| !w.contains(&row.symbol)) {
            continue;
        }
        symbols.push(symbol_entry(&market_of(row)?, &codes));
    }
    if let Some(w) = &wanted
        && symbols.len() != w.len()
    {
        return Err(unknown_symbol());
    }
    Ok(Json(json!({
        "timezone": "UTC",
        "serverTime": ms(c.cases.clock().now()),
        "rateLimits": [
            { "rateLimitType": "REQUEST_WEIGHT", "interval": "SECOND", "intervalNum": 1, "limit": 20 },
            { "rateLimitType": "ORDERS", "interval": "SECOND", "intervalNum": 1, "limit": 50 },
        ],
        "exchangeFilters": [],
        "symbols": symbols,
    })))
}

fn level(r: &LevelRow) -> [String; 2] {
    [fixed(&r.price), fixed(&r.quantity)]
}

/// `GET /api/v3/depth`: the aggregated resting orders; `limit` 1..=1000, default 100.
pub async fn depth(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    let symbol = symbol_param(&call.params)?;
    let limit = call.params.limit(100, 1000)?;
    market(&c, &symbol).await?;
    let bids = data::depth_side(&c.cases, &symbol, "buy", limit).await?;
    let asks = data::depth_side(&c.cases, &symbol, "sell", limit).await?;
    let id = data::last_update_id(&c.cases).await?;
    Ok(Json(json!({
        "lastUpdateId": id,
        "bids": bids.iter().map(level).collect::<Vec<_>>(),
        "asks": asks.iter().map(level).collect::<Vec<_>>(),
    })))
}

/// `GET /api/v3/trades`: the newest public trades, oldest first; `limit` 1..=1000, default 500.
pub async fn trades(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    let symbol = symbol_param(&call.params)?;
    let limit = call.params.limit(500, 1000)?;
    market(&c, &symbol).await?;
    let mut rows = data::public_trades(&c.cases, &symbol, limit).await?;
    rows.reverse();
    let out: Vec<Value> = rows
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "price": fixed(&t.price),
                "qty": fixed(&t.quantity),
                "quoteQty": fixed(&t.quote_quantity),
                "time": ms(t.created_at),
                "isBuyerMaker": t.taker_side == "sell",
                "isBestMatch": true,
            })
        })
        .collect();
    Ok(Json(Value::Array(out)))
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

/// `GET /api/v3/klines`: candles built from the trades; `limit` 1..=1000, default 500.
pub async fn klines(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    let p = &call.params;
    let symbol = symbol_param(p)?;
    let seconds = interval_seconds(p.req("interval")?).ok_or_else(|| Fail::illegal("interval"))?;
    let limit = p.limit(500, 1000)?;
    market(&c, &symbol).await?;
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

async fn ticker_of(c: &Compat, symbol: &str) -> Result<Value, Fail> {
    let now = c.cases.clock().now();
    let t = data::ticker24(&c.cases, symbol, now).await?;
    let bid = data::depth_side(&c.cases, symbol, "buy", 1).await?;
    let ask = data::depth_side(&c.cases, symbol, "sell", 1).await?;
    let dec = |s: &Option<String>| s.as_deref().and_then(|v| v.parse::<Decimal>().ok());
    let (open, last) = (dec(&t.open), dec(&t.close));
    let change = match (open, last) {
        (Some(o), Some(l)) => l - o,
        _ => Decimal::ZERO,
    };
    let pct = match open {
        Some(o) if o > Decimal::ZERO => change / o * Decimal::from(100),
        _ => Decimal::ZERO,
    };
    let volume = dec(&t.volume).unwrap_or_default();
    let quote = dec(&t.quote_volume).unwrap_or_default();
    let weighted = if volume > Decimal::ZERO {
        quote / volume
    } else {
        Decimal::ZERO
    };
    let or_zero = |s: &Option<String>| fixed(s.as_deref().unwrap_or("0"));
    Ok(json!({
        "symbol": symbol,
        "priceChange": fixed_dec(change),
        "priceChangePercent": format!("{:.3}", pct.round_dp(3)),
        "weightedAvgPrice": fixed_dec(weighted),
        "prevClosePrice": or_zero(&t.open),
        "lastPrice": or_zero(&t.close),
        "lastQty": "0.00000000",
        "bidPrice": bid.first().map_or_else(|| "0.00000000".to_owned(), |l| fixed(&l.price)),
        "bidQty": bid.first().map_or_else(|| "0.00000000".to_owned(), |l| fixed(&l.quantity)),
        "askPrice": ask.first().map_or_else(|| "0.00000000".to_owned(), |l| fixed(&l.price)),
        "askQty": ask.first().map_or_else(|| "0.00000000".to_owned(), |l| fixed(&l.quantity)),
        "openPrice": or_zero(&t.open),
        "highPrice": or_zero(&t.high),
        "lowPrice": or_zero(&t.low),
        "volume": fixed_dec(volume),
        "quoteVolume": fixed_dec(quote),
        "openTime": ms(now - Duration::hours(24)),
        "closeTime": ms(now),
        "firstId": t.first_id.unwrap_or(-1),
        "lastId": t.last_id.unwrap_or(-1),
        "count": t.trades,
    }))
}

/// `GET /api/v3/ticker/24hr`: one `symbol`, or every market.
pub async fn ticker_24hr(State(c): State<Arc<Compat>>, req: Request) -> Reply {
    let call = Compat::open(req).await?;
    if let Some(symbol) = call.params.get("symbol") {
        let symbol = symbol.to_ascii_uppercase();
        market(&c, &symbol).await?;
        return Ok(Json(ticker_of(&c, &symbol).await?));
    }
    let rows = data::markets(&c.cases).await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        out.push(ticker_of(&c, &row.symbol).await?);
    }
    Ok(Json(Value::Array(out)))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: compat public endpoints answer the widespread shapes (XAP-30)"]
    fn public_endpoints() {}
}
