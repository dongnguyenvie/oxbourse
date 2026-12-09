//! `listSpotMarkets`: `GET /v1/spot/markets`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::MarketStatusBody;
use crate::app::UseCases;
use crate::domain::Market;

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
        }
    }
}

// The response of `listSpotMarkets`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListSpotMarketsOutputBody {
    #[schema(nullable = true)]
    markets: Vec<SpotMarketBody>,
}

// A single market answer (ENG-60): `{ market }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = SpotMarketOutput)]
pub struct SpotMarketOutputBody {
    market: SpotMarketBody,
}

impl SpotMarketOutputBody {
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
    summary = "Every spot market with its filters",
    responses((status = 200, description = "OK", body = ListSpotMarketsOutputBody))
)]
pub(super) async fn list_spot_markets(
    State(cases): State<Arc<UseCases>>,
) -> HttpResult<Json<ListSpotMarketsOutputBody>> {
    let markets = cases.list_spot_markets().await?;
    Ok(Json(ListSpotMarketsOutputBody {
        markets: markets
            .into_iter()
            .map(|(m, served)| SpotMarketBody::of(m, served))
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/spot/markets answers its contract and the problem codes"]
    fn list_spot_markets_http() {}
}
