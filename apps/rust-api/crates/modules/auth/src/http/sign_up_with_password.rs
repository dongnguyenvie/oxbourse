//! `signUpWithPassword`: `POST /v1/auth/password/sign-up`, public and rate limited per hashed
//! client address (10 per 10 minutes, ACC-200).

use std::sync::Arc;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use oxb_kernel_http::{HttpError, Json, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{
    ConsentInput, DeviceInput, SessionResponse, check_max, rate_limited, sign_in_context,
};
use crate::app::UseCases;

// A new account from an email and a password (no email verification).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignUpWithPasswordRequest {
    #[schema(max_length = 320)]
    email: String,
    /// 8 to 128 characters; outside them `WEAK_PASSWORD`
    #[schema(max_length = 1024)]
    password: String,
    #[schema(nullable = false)]
    consent: Option<ConsentInput>,
    device: DeviceInput,
}

#[utoipa::path(
    post,
    path = "/auth/password/sign-up",
    operation_id = "signUpWithPassword",
    tag = "auth",
    summary = "Sign up with an email and a password (ACC-200)",
    request_body = SignUpWithPasswordRequest,
    responses((status = 200, description = "OK", body = SessionResponse), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn sign_up_with_password(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    Json(body): Json<SignUpWithPasswordRequest>,
) -> Response {
    if let Some(wait) = cases
        .public_retry_after("signUpWithPassword", &ctx.client.ip)
        .await
    {
        return rate_limited(wait);
    }
    let checked = check_max("body.email", &body.email, 320)
        .and_then(|()| check_max("body.password", &body.password, 1024))
        .and_then(|()| sign_in_context(body.consent, body.device, &ctx));
    let sc = match checked {
        Ok(sc) => sc,
        Err(e) => return HttpError(e).into_response(),
    };
    match cases
        .sign_up_with_password(&body.email, &body.password, &sc)
        .await
    {
        Ok(out) => Json(SessionResponse::from(out)).into_response(),
        Err(e) => HttpError(e).into_response(),
    }
}
