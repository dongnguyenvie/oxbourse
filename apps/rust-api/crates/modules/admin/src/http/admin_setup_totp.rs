//! `adminSetupTotp`: `POST /v1/admin/auth/totp/setup`, public, 10 per minute per IP.

use std::sync::Arc;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use oxb_kernel_http::{HttpError, Json, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{check_len, limited, respond};
use crate::app::{RateKey, UseCases};

// The challenge of the first sign-in step.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSetupTotpRequest {
    /// From signIn
    #[schema(min_length = 1)]
    challenge_id: String,
}

// The authenticator to scan.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TotpSetup {
    otpauth_uri: String,
    secret: String,
}

#[utoipa::path(
    post,
    path = "/admin/auth/totp/setup",
    operation_id = "adminSetupTotp",
    tag = "admin-auth",
    summary = "First sign-in: the otpauth URI to scan",
    request_body = AdminSetupTotpRequest,
    responses((status = 200, description = "OK", body = TotpSetup), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_setup_totp(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    Json(body): Json<AdminSetupTotpRequest>,
) -> Response {
    if let Some(res) = limited(&cases, RateKey::TotpSetup, &ctx).await {
        return res;
    }
    if let Err(e) = check_len("body.challengeId", &body.challenge_id, 1, None) {
        return HttpError(e).into_response();
    }
    let out = cases.admin_setup_totp(&body.challenge_id).await;
    respond(out.map(|s| TotpSetup {
        otpauth_uri: s.otpauth_uri,
        secret: s.secret,
    }))
}
