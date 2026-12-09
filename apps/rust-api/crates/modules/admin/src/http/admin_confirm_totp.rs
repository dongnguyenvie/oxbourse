//! `adminConfirmTotp`: `POST /v1/admin/auth/totp/confirm`, public, 10 per minute per IP. `AdminTotpCodeRequest`
//! is declared here and shared with `adminVerifyTotp`.

use std::sync::Arc;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use oxb_kernel_http::{HttpError, Json, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{SessionBody, caller, check_len, limited, respond};
use crate::app::{AdminConfirmTotpInput, RateKey, UseCases};

// The challenge and an authenticator code.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminTotpCodeRequest {
    /// From signIn
    #[schema(min_length = 1)]
    pub(super) challenge_id: String,
    /// Authenticator code, or a recovery code
    #[schema(min_length = 6, max_length = 16)]
    pub(super) code: String,
}

impl AdminTotpCodeRequest {
    /// The field checks of the body.
    pub(super) fn check(&self) -> Result<(), oxb_kernel_core::AppError> {
        check_len("body.challengeId", &self.challenge_id, 1, None)?;
        check_len("body.code", &self.code, 6, Some(16))
    }
}

#[utoipa::path(
    post,
    path = "/admin/auth/totp/confirm",
    operation_id = "adminConfirmTotp",
    tag = "admin-auth",
    summary = "First sign-in: confirms the authenticator",
    description = "Returns the session and the recovery codes (shown once).",
    request_body = AdminTotpCodeRequest,
    responses((status = 200, description = "OK", body = SessionBody), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_confirm_totp(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    Json(body): Json<AdminTotpCodeRequest>,
) -> Response {
    if let Some(res) = limited(&cases, RateKey::TotpConfirm, &ctx).await {
        return res;
    }
    if let Err(e) = body.check() {
        return HttpError(e).into_response();
    }
    let input = AdminConfirmTotpInput {
        challenge_id: body.challenge_id,
        code: body.code,
    };
    let out = cases.admin_confirm_totp(&caller(&ctx), input).await;
    respond(out.map(SessionBody::from))
}
