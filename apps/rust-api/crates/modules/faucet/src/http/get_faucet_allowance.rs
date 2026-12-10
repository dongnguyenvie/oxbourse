//! `getFaucetAllowance`: `GET /v1/faucet/allowance` (FCT-6).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::UseCases;

// What the member may still top up of one asset today.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FaucetAllowanceAsset {
    /// The asset code, e.g. USDT
    asset: String,
    #[schema(format = Uuid)]
    asset_id: String,
    /// The daily cap less today's top-ups (UTC day), minor units
    left_today: String,
}

// The response of `getFaucetAllowance`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FaucetAllowance)]
pub struct GetFaucetAllowanceResponse {
    /// The assets of `faucetStatus`, ordered by code; empty when the faucet is off
    assets: Vec<FaucetAllowanceAsset>,
}

#[utoipa::path(
    get,
    path = "/faucet/allowance",
    operation_id = "getFaucetAllowance",
    tag = "faucet",
    summary = "What the member may still top up from the demo faucet today, per asset",
    security(("memberBearer" = [])),
    responses(
        (status = 200, description = "OK", body = GetFaucetAllowanceResponse),
        oxb_kernel_http::openapi::Unauthorized
    )
)]
pub(super) async fn get_faucet_allowance(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
) -> HttpResult<Json<GetFaucetAllowanceResponse>> {
    let assets = cases
        .get_faucet_allowance(&member.user_id)
        .await?
        .into_iter()
        .map(|a| FaucetAllowanceAsset {
            asset: a.asset,
            asset_id: a.asset_id.to_string(),
            left_today: a.left_today.to_string(),
        })
        .collect();
    Ok(Json(GetFaucetAllowanceResponse { assets }))
}

// Tested in `crates/app/tests/faucet_ops_http.rs` (OXB-15.50, ENG-442, ENG-444).
