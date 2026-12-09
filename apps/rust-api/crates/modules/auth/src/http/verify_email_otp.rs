//! `verifyEmailOtp`: `POST /v1/auth/email-otp/verify`, public and rate limited per hashed client
//! address (10 per 10 minutes).

use std::sync::Arc;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use oxb_kernel_http::{HttpError, Json, RequestContext};

use super::schemas::{SessionResponse, VerifyOtpRequest, rate_limited};
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/auth/email-otp/verify",
    operation_id = "verifyEmailOtp",
    tag = "auth",
    summary = "Sign in with an email code",
    request_body = VerifyOtpRequest,
    responses((status = 200, description = "OK", body = SessionResponse), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn verify_email_otp(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    Json(body): Json<VerifyOtpRequest>,
) -> Response {
    if let Some(wait) = cases
        .public_retry_after("verifyEmailOtp", &ctx.client.ip)
        .await
    {
        return rate_limited(wait);
    }
    let (id, code, sc) = match body.into_parts(&ctx) {
        Ok(p) => p,
        Err(e) => return HttpError(e).into_response(),
    };
    match cases.verify_email_otp(&id, &code, &sc).await {
        Ok(out) => Json(SessionResponse::from(out)).into_response(),
        Err(e) => HttpError(e).into_response(),
    }
}
