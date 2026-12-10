//! `verifyStepUpPassword`: `POST /v1/auth/step-up/password`, with emailed codes off a password
//! re-entry marks the calling session stepped up for 5 minutes (SEC-9, ACC-202).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::check_max;
use super::verify_step_up_otp::VerifyStepUpOtpResponse;
use crate::app::UseCases;

// The body of `verifyStepUpPassword`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifyStepUpPasswordRequest {
    #[schema(max_length = 1024)]
    password: String,
}

#[utoipa::path(
    post,
    path = "/auth/step-up/password",
    operation_id = "verifyStepUpPassword",
    tag = "auth",
    summary = "Step up with the password (emailed codes off): money-moving actions are allowed for 5 minutes (SEC-9)",
    security(("memberBearer" = [])),
    request_body = VerifyStepUpPasswordRequest,
    responses((status = 200, description = "OK", body = VerifyStepUpOtpResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn verify_step_up_password(
    State(cases): State<Arc<UseCases>>,
    MemberAuthSkipConsent(member): MemberAuthSkipConsent,
    Json(body): Json<VerifyStepUpPasswordRequest>,
) -> HttpResult<Json<VerifyStepUpOtpResponse>> {
    check_max("body.password", &body.password, 1024)?;
    let until = cases
        .verify_step_up_password(&member.user_id, &member.session_id, &body.password)
        .await?;
    Ok(Json(VerifyStepUpOtpResponse::new(until)))
}
