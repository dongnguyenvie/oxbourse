//! `signOut`: `POST /v1/auth/sign-out`; no consent needed.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent};

use super::schemas::OkResponse;
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/auth/sign-out",
    operation_id = "signOut",
    tag = "auth",
    summary = "Sign out this device",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = OkResponse), oxb_kernel_http::openapi::Unauthorized)
)]
pub(super) async fn sign_out(
    State(cases): State<Arc<UseCases>>,
    MemberAuthSkipConsent(m): MemberAuthSkipConsent,
) -> HttpResult<Json<OkResponse>> {
    cases.sign_out(&m.session_id).await?;
    Ok(Json(OkResponse::new(true)))
}
