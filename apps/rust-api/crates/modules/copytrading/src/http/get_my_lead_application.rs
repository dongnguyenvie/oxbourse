//! `getMyLeadApplication`: `GET /v1/copy/lead-applications/me`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::schemas::{LeadApplicationResponse, member_id};
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/copy/lead-applications/me",
    operation_id = "getMyLeadApplication",
    tag = "copytrading",
    summary = "My latest lead trader application",
    security(("memberBearer" = [])),
    responses(
        (status = 200, description = "OK", body = LeadApplicationResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I never applied: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn get_my_lead_application(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
) -> HttpResult<Json<LeadApplicationResponse>> {
    let out = cases.get_my_lead_application(member_id(&auth)?).await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_applications_and_their_review`, OXB-9.11).
