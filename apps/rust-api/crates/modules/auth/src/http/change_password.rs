//! `changePassword`: `POST /v1/auth/password/change` (ACC-202).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{ConsentedMember, OkResponse, check_max};
use crate::app::UseCases;

// The body of `changePassword`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangePasswordRequest {
    #[schema(max_length = 1024)]
    current_password: String,
    /// 8 to 128 characters; outside them `WEAK_PASSWORD`
    #[schema(max_length = 1024)]
    new_password: String,
}

#[utoipa::path(
    post,
    path = "/auth/password/change",
    operation_id = "changePassword",
    tag = "auth",
    summary = "Change the password with the current one; the other sessions end (ACC-202)",
    security(("memberBearer" = [])),
    request_body = ChangePasswordRequest,
    responses((status = 200, description = "OK", body = OkResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn change_password(
    State(cases): State<Arc<UseCases>>,
    m: ConsentedMember,
    Json(body): Json<ChangePasswordRequest>,
) -> HttpResult<Json<OkResponse>> {
    check_max("body.currentPassword", &body.current_password, 1024)?;
    check_max("body.newPassword", &body.new_password, 1024)?;
    cases
        .change_password(
            &m.user_id,
            &m.session_id,
            &body.current_password,
            &body.new_password,
        )
        .await?;
    Ok(Json(OkResponse::new(true)))
}
