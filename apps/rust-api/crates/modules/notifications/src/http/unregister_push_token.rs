//! `unregisterPushToken`: `DELETE /v1/push-tokens?token=`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::OkAckResponse;
use crate::app::UseCases;
use crate::domain::constants::TOKEN_MAX;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UnregisterPushTokenQuery {
    #[param(min_length = 1, max_length = 300, explode = false)]
    token: Option<String>,
}

#[utoipa::path(
    delete,
    path = "/push-tokens",
    operation_id = "unregisterPushToken",
    tag = "notifications",
    summary = "Remove a push token",
    params(UnregisterPushTokenQuery),
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = OkAckResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn unregister_push_token(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    Query(q): Query<UnregisterPushTokenQuery>,
) -> HttpResult<Json<OkAckResponse>> {
    // An empty `token=` is no token (empty query values are skipped).
    let token = q.token.unwrap_or_default();
    if token.chars().count() > TOKEN_MAX {
        return Err(AppError::validation([FieldError::new(
            "query.token",
            format!("expected length <= {TOKEN_MAX}"),
        )])
        .into());
    }
    cases.unregister_push_token(&m.user_id, &token).await?;
    Ok(Json(OkAckResponse::new(true)))
}
