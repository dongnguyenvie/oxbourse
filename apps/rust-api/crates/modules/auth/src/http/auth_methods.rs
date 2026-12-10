//! `authMethods`: `GET /v1/auth/methods`, public: the member sign-in methods on (ACC-197).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::Json;
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::UseCases;

// The member sign-in methods this deployment has on.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthMethodsResponse {
    /// Email + password sign-up and sign-in (`AUTH_PASSWORD_ENABLED`)
    password: bool,
    /// Emailed one-time codes for sign-in, step-up and email change (`AUTH_EMAIL_CODE_ENABLED`)
    email_code: bool,
    /// Google sign-in (a client id is configured)
    google: bool,
}

#[utoipa::path(
    get,
    path = "/auth/methods",
    operation_id = "authMethods",
    tag = "auth",
    summary = "The member sign-in methods this deployment has on (ACC-197)",
    responses((status = 200, description = "OK", body = AuthMethodsResponse))
)]
pub(super) async fn auth_methods(State(cases): State<Arc<UseCases>>) -> Json<AuthMethodsResponse> {
    let m = cases.auth_methods();
    Json(AuthMethodsResponse {
        password: m.password,
        email_code: m.email_code,
        google: m.google,
    })
}
