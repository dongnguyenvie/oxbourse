//! `updateMyLeadPortfolio`: `PATCH /v1/copy/lead-portfolios/me`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::schemas::{LeadPortfolioResponse, VisibilityChoice, invalid, member_id};
use crate::app::{UpdateMyLeadPortfolioInput, UseCases};

// The body of `updateMyLeadPortfolio` (CPY-3): a field left out stays as it is.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateMyLeadPortfolioRequest {
    /// 3 to 32 characters after trimming
    #[serde(default)]
    #[schema(nullable = false, min_length = 3, max_length = 32)]
    nickname: Option<String>,
    /// At most 500 characters
    #[serde(default)]
    #[schema(nullable = false, max_length = 500)]
    bio: Option<String>,
    /// A file of the `files` module
    #[serde(default)]
    #[schema(nullable = false)]
    avatar_file_id: Option<Uuid>,
    /// Private: joinable only with the invite code
    #[serde(default)]
    #[schema(nullable = false)]
    visibility: Option<VisibilityChoice>,
    /// 1 up to the staff cap (at most 1000)
    #[serde(default)]
    #[schema(nullable = false, minimum = 1, maximum = 1000)]
    max_copiers: Option<i32>,
    /// Minor units of USDT, an integer in a string
    #[serde(default)]
    #[schema(nullable = false, pattern = "^[0-9]{1,18}$")]
    min_copy_amount: Option<String>,
    /// Profit share in basis points
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 2000)]
    profit_share_bps: Option<i32>,
    /// Empty: every symbol; at most 200
    #[serde(default)]
    #[schema(nullable = false, max_items = 200)]
    allowed_symbols: Option<Vec<String>>,
    /// Slippage cap of mirrored orders in basis points from the lead's fill price; 0 returns to
    /// the exchange default (CPY-74)
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 1000)]
    max_slippage_bps: Option<i32>,
}

#[utoipa::path(
    patch,
    path = "/copy/lead-portfolios/me",
    operation_id = "updateMyLeadPortfolio",
    tag = "copytrading",
    summary = "Change my lead portfolio's profile and settings",
    security(("memberBearer" = [])),
    request_body = UpdateMyLeadPortfolioRequest,
    responses(
        (status = 200, description = "OK", body = LeadPortfolioResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I have no lead portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "LEAD_NICKNAME_TAKEN", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn update_my_lead_portfolio(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<UpdateMyLeadPortfolioRequest>,
) -> HttpResult<Json<LeadPortfolioResponse>> {
    let min_copy_amount = body
        .min_copy_amount
        .map(|s| {
            s.parse::<i64>()
                .ok()
                .filter(|n| *n >= 0)
                .ok_or_else(|| invalid("body.minCopyAmount", "expected a non-negative integer"))
        })
        .transpose()?;
    let out = cases
        .update_my_lead_portfolio(UpdateMyLeadPortfolioInput {
            member_id: member_id(&auth)?,
            nickname: body.nickname,
            bio: body.bio,
            avatar_file_id: body.avatar_file_id,
            visibility: body.visibility.map(Into::into),
            max_copiers: body.max_copiers,
            min_copy_amount,
            profit_share_bps: body.profit_share_bps,
            allowed_symbols: body.allowed_symbols,
            max_slippage_bps: body.max_slippage_bps,
        })
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`portfolio_settings`, OXB-9.11).
