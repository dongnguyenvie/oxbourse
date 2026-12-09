//! `adminCreateSpotMarket`: `POST /v1/admin/spot/markets`.

use std::str::FromStr;
use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::list_spot_markets::SpotMarketResponse;
use super::schemas::meta;
use crate::app::{AdminCreateSpotMarketInput, UseCases};

fn default_price_band_bps() -> u32 {
    1000
}

fn default_fee_bps() -> u32 {
    10
}

fn default_slippage_bps() -> u32 {
    500
}

// The body of `adminCreateSpotMarket` (XAD-21). Decimals are strings.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminCreateSpotMarketRequest {
    /// 1 to 20 of A-Z and 0-9
    symbol: String,
    #[schema(format = Uuid)]
    base_asset_id: String,
    #[schema(format = Uuid)]
    quote_asset_id: String,
    /// Price step, quote per base
    tick_size: String,
    /// Quantity step, base
    step_size: String,
    /// Least price × quantity, quote
    min_notional: String,
    #[serde(default = "default_price_band_bps")]
    #[schema(default = 1000, maximum = 10000)]
    price_band_bps: u32,
    #[serde(default = "default_fee_bps")]
    #[schema(default = 10, maximum = 10000)]
    maker_fee_bps: u32,
    #[serde(default = "default_fee_bps")]
    #[schema(default = 10, maximum = 10000)]
    taker_fee_bps: u32,
    #[serde(default = "default_slippage_bps")]
    #[schema(default = 500, maximum = 10000)]
    market_max_slippage_bps: u32,
}

fn uuid(field: &str, text: &str) -> Result<Uuid, AppError> {
    Uuid::from_str(text)
        .map_err(|_| AppError::validation([FieldError::new(format!("body.{field}"), "a uuid")]))
}

#[utoipa::path(
    post,
    path = "/admin/spot/markets",
    operation_id = "adminCreateSpotMarket",
    tag = "admin-spot",
    summary = "Create a spot market",
    security(("adminBearer" = [])),
    request_body = AdminCreateSpotMarketRequest,
    responses((status = 201, description = "Created", body = SpotMarketResponse), (status = 409, description = "A market with that symbol exists: MARKET_EXISTS", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_create_spot_market(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Json(body): Json<AdminCreateSpotMarketRequest>,
) -> HttpResult<(axum::http::StatusCode, Json<SpotMarketResponse>)> {
    let meta = meta(ctx);
    cases
        .require(
            &admin,
            &meta,
            "adminCreateSpotMarket",
            PermissionKey::ExchangeMarketsWrite,
        )
        .await?;
    let input = AdminCreateSpotMarketInput {
        base_asset_id: uuid("baseAssetId", &body.base_asset_id)?,
        quote_asset_id: uuid("quoteAssetId", &body.quote_asset_id)?,
        symbol: body.symbol,
        tick_size: body.tick_size,
        step_size: body.step_size,
        min_notional: body.min_notional,
        price_band_bps: body.price_band_bps,
        maker_fee_bps: body.maker_fee_bps,
        taker_fee_bps: body.taker_fee_bps,
        market_max_slippage_bps: body.market_max_slippage_bps,
    };
    let (market, served) = cases
        .admin_create_spot_market(&admin.admin_id, input, meta)
        .await?;
    Ok((
        axum::http::StatusCode::CREATED,
        Json(SpotMarketResponse::of(market, served)),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/admin/spot/markets answers its contract and the problem codes"]
    fn admin_create_spot_market_http() {}
}
