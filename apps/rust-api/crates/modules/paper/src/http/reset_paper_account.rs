//! `resetPaperAccount`: `POST /v1/paper/reset` (PAP-1, PAP-6).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::paper_account::{PaperAccountResponse, member_id};
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/paper/reset",
    operation_id = "resetPaperAccount",
    tag = "paper",
    summary = "Reset the paper book to the faucet amount",
    security(("memberBearer" = [])),
    responses(
        (status = 200, description = "OK", body = PaperAccountResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 409, description = "Paper funds are locked or a paper stake is open: OPERATION_IN_PROGRESS", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn reset_paper_account(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
) -> HttpResult<Json<PaperAccountResponse>> {
    let out = cases.reset_paper_account(member_id(&m.user_id)?).await?;
    Ok(Json(out.into()))
}

// Tested on the booted app in `crates/app/tests/paper_http.rs` (`reset_paper_account_http`).
