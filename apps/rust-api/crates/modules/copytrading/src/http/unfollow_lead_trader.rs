//! `unfollowLeadTrader`: `POST /v1/copy/follows/{portfolioId}/unfollow`.

use std::sync::Arc;

use axum::extract::{Path, State};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::copy_wallet_schemas::CopyWalletResponse;
use super::schemas::member_id;
use crate::app::{UnfollowLeadTraderInput, UseCases};

// The body of `unfollowLeadTrader` (CPY-14).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnfollowLeadTraderRequest {
    /// True: close every copy position at market. False: keep them open as my own.
    close_positions: bool,
}

#[utoipa::path(
    post,
    path = "/copy/follows/{portfolioId}/unfollow",
    operation_id = "unfollowLeadTrader",
    tag = "copytrading",
    summary = "Stop copying a lead trader",
    security(("memberBearer" = [])),
    params(("portfolioId" = Uuid, Path, description = "The lead portfolio")),
    request_body = UnfollowLeadTraderRequest,
    responses(
        (status = 200, description = "OK", body = CopyWalletResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I have no open copy wallet on the portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs cannot be reached: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn unfollow_lead_trader(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(portfolio_id): Path<Uuid>,
    Json(body): Json<UnfollowLeadTraderRequest>,
) -> HttpResult<Json<CopyWalletResponse>> {
    let out = cases
        .unfollow_lead_trader(UnfollowLeadTraderInput {
            copier_id: member_id(&auth)?,
            portfolio_id,
            close_positions: body.close_positions,
        })
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`copy_wallet_lifecycle`, OXB-9.11).
