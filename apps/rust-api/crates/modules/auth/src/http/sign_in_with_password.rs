//! `signInWithPassword`: `POST /v1/auth/password/sign-in`, public and rate limited per hashed
//! client address (10 per 10 minutes) and per address (ACC-199).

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

// Signs in with an email and its password.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignInWithPasswordRequest {
    #[schema(max_length = 320)]
    email: String,
    #[schema(max_length = 1024)]
    password: String,
    #[schema(nullable = false)]
    consent: Option<ConsentInput>,
    device: DeviceInput,
}

#[utoipa::path(
    post,
    path = "/auth/password/sign-in",
    operation_id = "signInWithPassword",
    tag = "auth",
    summary = "Sign in with an email and a password (ACC-199)",
    request_body = SignInWithPasswordRequest,
    responses((status = 200, description = "OK", body = SessionResponse), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn sign_in_with_password(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    Json(body): Json<SignInWithPasswordRequest>,
) -> Response {
    if let Some(wait) = cases
        .public_retry_after("signInWithPassword", &ctx.client.ip)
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
        .sign_in_with_password(&body.email, &body.password, &sc)
        .await
    {
        Ok(out) => Json(SessionResponse::from(out)).into_response(),
        Err(e) => HttpError(e).into_response(),
    }
}
