//! `requestStepUpOtp`: `POST /v1/auth/step-up/otp`, the signed-in member's step-up code (SEC-9).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{ConsentedMember, OtpLocale, RequestOtpOutputBody, client_meta};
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
    member: ConsentedMember,
    ctx: RequestContext,
    Json(body): Json<RequestStepUpOtpInput>,
) -> HttpResult<Json<RequestOtpOutputBody>> {
    let ip = client_meta(&ctx).ip;
    let c = cases
        .request_step_up_otp(&member.user_id, body.locale.into(), &ip)
        .await?;
    Ok(Json(RequestOtpOutputBody {
        challenge: c.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/auth/step-up/otp answers its contract and the problem codes"]
    fn request_step_up_otp_http() {}
}
