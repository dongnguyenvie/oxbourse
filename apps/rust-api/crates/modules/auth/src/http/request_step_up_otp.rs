//! `requestStepUpOtp`: `POST /v1/auth/step-up/otp`, the signed-in member's step-up code (SEC-9).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{OtpLocale, RequestOtpOutputBody};
use crate::app::UseCases;

// Mails a step-up code to the member's own email.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RequestStepUpOtpInput {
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
    request_body = RequestStepUpOtpInput,
    responses((status = 200, description = "OK", body = RequestOtpOutputBody))
)]
pub(super) async fn request_step_up_otp(
    State(cases): State<Arc<UseCases>>,
    MemberAuthSkipConsent(me): MemberAuthSkipConsent,
    Json(body): Json<RequestStepUpOtpInput>,
) -> HttpResult<Json<RequestOtpOutputBody>> {
    let c = cases
        .request_step_up_otp(&me.user_id, body.locale.into())
        .await?;
    Ok(Json(RequestOtpOutputBody {
        challenge: c.into(),
    }))
}
