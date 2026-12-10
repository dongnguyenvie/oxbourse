//! `setPassword`: `PUT /v1/auth/password` (ACC-201).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{OkResponse, check_max};
use crate::app::UseCases;

// The body of `setPassword`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPasswordRequest {
    /// 8 to 128 characters; outside them `WEAK_PASSWORD`
    #[schema(max_length = 1024)]
    password: String,
}

#[utoipa::path(
    put,
    path = "/auth/password",
    operation_id = "setPassword",
    tag = "auth",
    summary = "Set a password; with emailed codes on, after a step-up (ACC-201, SEC-9)",
    security(("memberBearer" = [])),
    request_body = SetPasswordRequest,
    responses((status = 200, description = "OK", body = OkResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn set_password(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<SetPasswordRequest>,
) -> HttpResult<Json<OkResponse>> {
    check_max("body.password", &body.password, 1024)?;
    cases.set_password(&member, &body.password).await?;
    Ok(Json(OkResponse::new(true)))
}
