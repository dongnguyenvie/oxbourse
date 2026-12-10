//! `verifyStepUpOtp`: `POST /v1/auth/step-up/verify`, marks the calling session stepped up for 5 minutes
//! (SEC-9).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{check_max, check_uuid};
use crate::app::UseCases;

// The body of `verifyStepUpOtp`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifyStepUpOtpRequest {
    #[schema(format = Uuid)]
    challenge_id: String,
    #[schema(max_length = 16)]
    code: String,
}

// The response of `verifyStepUpOtp`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifyStepUpOtpResponse {
    /// Money-moving operations accept the step-up until this time
    step_up_expires_at: DateTime<Utc>,
}

impl VerifyStepUpOtpResponse {
    /// The response of a step-up that holds until `until`.
    pub(super) fn new(until: DateTime<Utc>) -> Self {
        Self {
            step_up_expires_at: until,
        }
    }
}

#[utoipa::path(
    post,
    path = "/auth/step-up/verify",
    operation_id = "verifyStepUpOtp",
    tag = "auth",
    summary = "Verify a step-up code: money-moving actions are allowed for 5 minutes (SEC-9)",
    security(("memberBearer" = [])),
    request_body = VerifyStepUpOtpRequest,
    responses((status = 200, description = "OK", body = VerifyStepUpOtpResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn verify_step_up_otp(
    State(cases): State<Arc<UseCases>>,
    MemberAuthSkipConsent(member): MemberAuthSkipConsent,
    Json(body): Json<VerifyStepUpOtpRequest>,
) -> HttpResult<Json<VerifyStepUpOtpResponse>> {
    check_uuid("body.challengeId", &body.challenge_id)?;
    check_max("body.code", &body.code, 16)?;
    let until = cases
        .verify_step_up_otp(
            &member.user_id,
            &member.session_id,
            &body.challenge_id,
            &body.code,
        )
        .await?;
    Ok(Json(VerifyStepUpOtpResponse {
        step_up_expires_at: until,
    }))
}

// Tested through the router in `crates/app/tests/users_auth_http.rs` (OXB-15.32, ENG-444).
