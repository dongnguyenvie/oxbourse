//! `claimPaperFunds`: `POST /v1/paper/claim` (PAP-1).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::paper_account::{PaperAccountResponse, member_id};
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/paper/claim",
    operation_id = "claimPaperFunds",
    tag = "paper",
    summary = "Claim 10 000 paper USDT, once per 24 hours",
    security(("memberBearer" = [])),
    responses(
        (status = 200, description = "OK", body = PaperAccountResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 429, description = "Claimed within the last 24 hours: RATE_LIMITED (Retry-After says when)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn claim_paper_funds(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
) -> HttpResult<Json<PaperAccountResponse>> {
    let out = cases.claim_paper_funds(member_id(&m.user_id)?).await?;
    Ok(Json(out.into()))
}

// Tested on the booted app in `crates/app/tests/paper_http.rs` (`claim_paper_funds_http`).
