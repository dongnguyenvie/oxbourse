//! `faucetStatus`: `GET /v1/faucet` (FCT-5).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::{StatusAsset, UseCases};

// One asset the faucet issues and its caps.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FaucetStatusAsset {
    /// The asset code, e.g. USDT
    asset: String,
    #[schema(format = Uuid)]
    asset_id: String,
    /// The cap of one top-up, minor units
    per_request_max: String,
    /// The cap of a member's top-ups per UTC day, minor units
    daily_max: String,
}

impl From<StatusAsset> for FaucetStatusAsset {
    fn from(a: StatusAsset) -> Self {
        Self {
            asset: a.asset,
            asset_id: a.asset_id.to_string(),
            per_request_max: a.per_request_max.to_string(),
            daily_max: a.daily_max.to_string(),
        }
    }
}

// The response of `faucetStatus`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FaucetStatusOutputBody {
    /// DEMO_FAUCET_ENABLED: show the top-up and the demo banner only when true
    enabled: bool,
    /// Staff paused member top-ups
    paused: bool,
    /// The assets that can be topped up, ordered by code; empty when off
    assets: Vec<FaucetStatusAsset>,
}

#[utoipa::path(
    get,
    path = "/faucet",
    operation_id = "faucetStatus",
    tag = "faucet",
    summary = "Whether the demo faucet is on, paused, and the assets and caps it issues",
    responses((status = 200, description = "OK", body = FaucetStatusOutputBody))
)]
pub(super) async fn faucet_status(
    State(cases): State<Arc<UseCases>>,
) -> HttpResult<Json<FaucetStatusOutputBody>> {
    let s = cases.faucet_status().await?;
    Ok(Json(FaucetStatusOutputBody {
        enabled: s.enabled,
        paused: s.paused,
        assets: s.assets.into_iter().map(Into::into).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/faucet answers its contract without a session"]
    fn faucet_status_http() {}
}
