//! `confirmEmailChange`: `POST /v1/me/email-change/confirm`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::{ConfirmCodeRequest, ConsentedMember};
use crate::app::UseCases;

// The new email.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmEmailChangeResponse {
    email: String,
}

#[utoipa::path(
    post,
    path = "/me/email-change/confirm",
    operation_id = "confirmEmailChange",
    tag = "users",
    summary = "Confirm the new email",
    security(("memberBearer" = [])),
    request_body = ConfirmCodeRequest,
    responses((status = 200, description = "OK", body = ConfirmEmailChangeResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn confirm_email_change(
    State(cases): State<Arc<UseCases>>,
    member: ConsentedMember,
    Json(body): Json<ConfirmCodeRequest>,
) -> HttpResult<Json<ConfirmEmailChangeResponse>> {
    let code = body.checked()?;
    let email = cases.confirm_email_change(&member.user_id, &code).await?;
    Ok(Json(ConfirmEmailChangeResponse { email }))
}
