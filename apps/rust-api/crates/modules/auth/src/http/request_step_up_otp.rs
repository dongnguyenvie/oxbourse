//! `requestStepUpOtp`: `POST /v1/auth/step-up/email-otp` (SEC-9).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{OtpLocale, RequestOtpOutputBody};
use crate::app::UseCases;

// The language of the code mail.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RequestStepUpOtpInput {
    #[serde(default)]
    #[schema(inline)]
    locale: OtpLocale,
}

#[utoipa::path(
    post,
    path = "/auth/step-up/email-otp",
    operation_id = "requestStepUpOtp",
    tag = "auth",
    summary = "Email a step-up code to my address",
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
