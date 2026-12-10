//! `getMyCopyWallet`: `GET /v1/copy/follows/{portfolioId}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use super::copy_wallet_schemas::CopyWalletResponse;
use super::schemas::member_id;
use crate::app::UseCases;

// The path of `getMyCopyWallet`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct GetMyCopyWalletPath {
    #[serde(rename = "portfolioId")]
    #[param(format = Uuid)]
    portfolio_id: Uuid,
}

#[utoipa::path(
    get,
    path = "/copy/follows/{portfolioId}",
    operation_id = "getMyCopyWallet",
    tag = "copytrading",
    summary = "My copy wallet on a portfolio, with equity and PnL",
    security(("memberBearer" = [])),
    params(GetMyCopyWalletPath),
    responses(
        (status = 200, description = "OK", body = CopyWalletResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I never followed the portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs cannot be reached: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn get_my_copy_wallet(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(p): Path<GetMyCopyWalletPath>,
) -> HttpResult<Json<CopyWalletResponse>> {
    let wallet = cases
        .get_my_copy_wallet(member_id(&auth)?, p.portfolio_id)
        .await?;
    Ok(Json(wallet.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`copy_wallet_lifecycle`, OXB-9.11).
