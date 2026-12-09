//! `requestStepUpOtp`: `POST /v1/auth/step-up/otp`, the signed-in member's step-up code (SEC-9).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{OtpLocale, RequestOtpResponse};
use crate::app::UseCases;

// Mails a step-up code to the member's own email.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RequestStepUpOtpRequest {
    #[serde(default)]
    #[schema(inline)]
    locale: OtpLocale,
}

#[utoipa::path(
    post,
    path = "/auth/step-up/otp",
    operation_id = "requestStepUpOtp",
    tag = "auth",
    summary = "Email a step-up code to the signed-in member (money-moving actions, SEC-9)",
    security(("memberBearer" = [])),
    request_body = RequestStepUpOtpRequest,
    responses((status = 200, description = "OK", body = RequestOtpResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn request_step_up_otp(
    State(cases): State<Arc<UseCases>>,
    MemberAuthSkipConsent(me): MemberAuthSkipConsent,
    Json(body): Json<RequestStepUpOtpRequest>,
) -> HttpResult<Json<RequestOtpResponse>> {
    let c = cases
        .request_step_up_otp(&me.user_id, body.locale.into())
        .await?;
    Ok(Json(RequestOtpResponse {
        challenge: c.into(),
    }))
}
