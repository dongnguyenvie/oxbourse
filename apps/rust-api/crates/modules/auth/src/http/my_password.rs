//! `myPassword`: `GET /v1/auth/password`, whether the member has a password (ACC-201).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::ConsentedMember;
use crate::app::UseCases;

// The member's password standing.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MyPasswordResponse {
    /// The member has set a password
    has_password: bool,
}

#[utoipa::path(
    get,
    path = "/auth/password",
    operation_id = "myPassword",
    tag = "auth",
    summary = "Whether the signed-in member has a password (ACC-201)",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = MyPasswordResponse), oxb_kernel_http::openapi::Unauthorized)
)]
pub(super) async fn my_password(
    State(cases): State<Arc<UseCases>>,
    m: ConsentedMember,
) -> HttpResult<Json<MyPasswordResponse>> {
    Ok(Json(MyPasswordResponse {
        has_password: cases.my_password(&m.user_id).await?,
    }))
}
