//! `signOutEverywhere`: `POST /v1/auth/sign-out-everywhere`; no consent needed.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent};

use super::schemas::OkResponse;
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/auth/sign-out-everywhere",
    operation_id = "signOutEverywhere",
    tag = "auth",
    summary = "Sign out every device",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = OkResponse), oxb_kernel_http::openapi::Unauthorized)
)]
pub(super) async fn sign_out_everywhere(
    State(cases): State<Arc<UseCases>>,
    MemberAuthSkipConsent(m): MemberAuthSkipConsent,
) -> HttpResult<Json<OkResponse>> {
    cases.sign_out_everywhere(&m.user_id).await?;
    Ok(Json(OkResponse::new(true)))
}
