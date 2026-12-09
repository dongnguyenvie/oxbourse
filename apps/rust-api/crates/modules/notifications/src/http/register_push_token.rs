//! `registerPushToken`: `POST /v1/push-tokens` (NTF-9).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use oxb_mod_auth_port::schemas::DevicePlatformInput;
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::OkAckResponse;
use crate::app::{RegisterPushTokenInput, UseCases};
use crate::domain::constants::{DEVICE_ID_MAX, TOKEN_MAX};

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegisterPushTokenRequest {
    /// Expo push token
    #[schema(min_length = 1, max_length = 300)]
    token: String,
    #[schema(min_length = 1, max_length = 200)]
    device_id: String,
    #[schema(inline)]
    platform: DevicePlatformInput,
}

/// The length checks of one field.
fn check_len(errs: &mut Vec<FieldError>, location: &str, v: &str, max: usize) {
    let n = v.chars().count();
    if n < 1 {
        errs.push(FieldError::new(location, "expected length >= 1"));
    } else if n > max {
        errs.push(FieldError::new(
            location,
            format!("expected length <= {max}"),
        ));
    }
}

#[utoipa::path(
    post,
    path = "/push-tokens",
    operation_id = "registerPushToken",
    tag = "notifications",
    summary = "Register this device's push token",
    request_body = RegisterPushTokenRequest,
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = OkAckResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn register_push_token(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    Json(body): Json<RegisterPushTokenRequest>,
) -> HttpResult<Json<OkAckResponse>> {
    let mut errs = Vec::new();
    check_len(&mut errs, "body.token", &body.token, TOKEN_MAX);
    check_len(&mut errs, "body.deviceId", &body.device_id, DEVICE_ID_MAX);
    if !errs.is_empty() {
        return Err(AppError::validation(errs).into());
    }
    cases
        .register_push_token(
            &m.user_id,
            RegisterPushTokenInput {
                token: body.token,
                device_id: body.device_id,
                platform: body.platform.as_str(),
            },
        )
        .await?;
    Ok(Json(OkAckResponse::new(true)))
}
