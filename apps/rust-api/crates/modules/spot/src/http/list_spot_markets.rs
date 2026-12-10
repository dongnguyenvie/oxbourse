//! `listSpotMarkets`: `GET /v1/spot/markets`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::MarketStatusBody;
use crate::app::{Stats24h, UseCases};
use crate::domain::Market;

// The last 24 hours of one spot market (SPT-31). Decimals are strings.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = Spot24hStats)]
pub struct Spot24hStatsBody {
    /// From the window's first trade price to its last, percent with 2 decimals (`-3.08`)
    price_change_pct: String,
    /// Highest trade price
    high: String,
    /// Lowest trade price
    low: String,
    /// Base quantity traded
    volume: String,
    /// Quote value traded
    quote_volume: String,
}

impl From<Stats24h> for Spot24hStatsBody {
    fn from(s: Stats24h) -> Self {
        Self {
            price_change_pct: s.price_change_pct,
            high: s.high,
            low: s.low,
            volume: s.volume,
            quote_volume: s.quote_volume,
        }
    }
}

// One spot market and its filters (SPT-10). Decimals are strings.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = SpotMarket)]
pub(super) struct SpotMarketBody {
    symbol: String,
    #[schema(format = Uuid)]
    base_asset_id: String,
    #[schema(format = Uuid)]
    quote_asset_id: String,
    /// Price step, quote per base (`PRICE_FILTER.tickSize`)
    tick_size: String,
    /// Quantity step, base (`LOT_SIZE.stepSize`)
    step_size: String,
    /// Least price × quantity, quote (`NOTIONAL.minNotional`)
    min_notional: String,
    /// A limit price within this many bps of the last price (`PERCENT_PRICE`)
    price_band_bps: u32,
    maker_fee_bps: u32,
    taker_fee_bps: u32,
    /// HALTED takes cancels only
    #[schema(inline)]
    status: MarketStatusBody,
    #[schema(required = true)]
    last_price: Option<String>,
    /// True when an engine shard serves the market (ENGINE_SHARDS)
    served: bool,
    /// The last 24 hours (SPT-31); `null` when the market did not trade in them, and in the
    /// staff answers
    #[serde(rename = "stats24h")]
    #[schema(required = true)]
    stats_24h: Option<Spot24hStatsBody>,
}

impl SpotMarketBody {
    pub(super) fn of(m: Market, served: bool) -> Self {
        Self {
            symbol: m.symbol,
            base_asset_id: m.base_asset_id.to_string(),
            quote_asset_id: m.quote_asset_id.to_string(),
            tick_size: m.tick_size.normalize().to_string(),
            step_size: m.step_size.normalize().to_string(),
            min_notional: m.min_notional.normalize().to_string(),
            price_band_bps: m.price_band_bps,
            maker_fee_bps: m.maker_fee_bps,
            taker_fee_bps: m.taker_fee_bps,
            status: m.status.into(),
            last_price: m.last_price.map(|p| p.normalize().to_string()),
            served,
            stats_24h: None,
        }
    }
}

// The response of `listSpotMarkets`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListSpotMarketsResponse {
    #[schema(nullable = true)]
    markets: Vec<SpotMarketBody>,
}

// A single market answer (ENG-60): `{ market }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = SpotMarketResponse)]
pub struct SpotMarketResponse {
    market: SpotMarketBody,
}

impl SpotMarketResponse {
    pub(super) fn of(m: Market, served: bool) -> Self {
        Self {
            market: SpotMarketBody::of(m, served),
        }
    }
}

#[utoipa::path(
    get,
    path = "/spot/markets",
    operation_id = "listSpotMarkets",
    tag = "spot",
    summary = "Every spot market with its filters, last price and last 24 hours",
    responses((status = 200, description = "OK", body = ListSpotMarketsResponse))
)]
pub(super) async fn list_spot_markets(
    State(cases): State<Arc<UseCases>>,
) -> HttpResult<Json<ListSpotMarketsResponse>> {
    let markets = cases.list_spot_markets().await?;
    let mut stats = cases.spot_stats_24h().await?;
    Ok(Json(ListSpotMarketsResponse {
        markets: markets
            .into_iter()
            .map(|(m, served)| {
                let stats_24h = stats.remove(&m.symbol).map(Into::into);
                SpotMarketBody {
                    stats_24h,
                    ..SpotMarketBody::of(m, served)
                }
            })
            .collect(),
    }))
}

// Tested through the router in `crates/app/tests/operations_http.rs` (OXB-15.32, ENG-444).
