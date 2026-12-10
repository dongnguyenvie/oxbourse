//! `updateMyCopyWallet`: `PATCH /v1/copy/follows/{portfolioId}`.

use std::sync::Arc;

use axum::extract::{Path, State};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::copy_wallet_schemas::{CopyModeChoice, CopyWalletResponse, minor};
use super::schemas::member_id;
use crate::app::{UpdateMyCopyWalletInput, UseCases};

// The body of `updateMyCopyWallet` (CPY-11..CPY-13): a field left out stays, 0 turns a control
// off.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateMyCopyWalletRequest {
    #[serde(default)]
    #[schema(nullable = false)]
    mode: Option<CopyModeChoice>,
    /// Minor units of USDT per mirrored order, for `fixed_amount` mode
    #[serde(default)]
    #[schema(nullable = false, pattern = "^[0-9]{1,18}$")]
    fixed_margin: Option<String>,
    /// 1 to 125; 0 follows the lead's leverage
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 125)]
    leverage: Option<i32>,
    /// Basis points; 0 is off
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 100_000)]
    take_profit_bps: Option<i32>,
    /// Basis points; 0 is off
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 10_000)]
    stop_loss_bps: Option<i32>,
    /// Basis points of the amount invested; 0 is off
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 10_000)]
    max_loss_bps: Option<i32>,
}

#[utoipa::path(
    patch,
    path = "/copy/follows/{portfolioId}",
    operation_id = "updateMyCopyWallet",
    tag = "copytrading",
    summary = "Change the copy controls of a copy wallet",
    security(("memberBearer" = [])),
    params(("portfolioId" = Uuid, Path, description = "The lead portfolio")),
    request_body = UpdateMyCopyWalletRequest,
    responses(
        (status = 200, description = "OK", body = CopyWalletResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I have no open copy wallet on the portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "The wallet no longer copies: COPY_NOT_ACTIVE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs cannot be reached: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn update_my_copy_wallet(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(portfolio_id): Path<Uuid>,
    Json(body): Json<UpdateMyCopyWalletRequest>,
) -> HttpResult<Json<CopyWalletResponse>> {
    let fixed_margin = body
        .fixed_margin
        .as_deref()
        .map(|s| minor("body.fixedMargin", s))
        .transpose()?;
    let out = cases
        .update_my_copy_wallet(UpdateMyCopyWalletInput {
            copier_id: member_id(&auth)?,
            portfolio_id,
            mode: body.mode.map(Into::into),
            fixed_margin,
            leverage: body.leverage,
            take_profit_bps: body.take_profit_bps,
            stop_loss_bps: body.stop_loss_bps,
            max_loss_bps: body.max_loss_bps,
        })
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`copy_wallet_lifecycle`, OXB-9.11).
