//! `createApiKey`: `POST /v1/api-keys`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{GuardState, HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{ApiKeyBody, ScopeChoice, member_id};
use crate::app::{CreateApiKeyInput, UseCases};

// The body of `createApiKey` (XAP-6).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateApiKeyRequest {
    /// 1 to 64 characters after trimming
    #[schema(min_length = 1, max_length = 64)]
    label: String,
    /// At least one; `WITHDRAW` is never granted
    #[schema(inline, min_items = 1)]
    scopes: Vec<ScopeChoice>,
    /// At most 20 IPv4 / IPv6 addresses; absent or empty: any IP
    #[serde(default)]
    #[schema(nullable = false, max_items = 20)]
    ip_allowlist: Option<Vec<String>>,
}

// The response of `createApiKey`: the key and its secret, shown this once (XAP-3).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateApiKeyResponse {
    api_key: ApiKeyBody,
    /// The HMAC secret (64 hex); never returned again
    secret_key: String,
}

#[utoipa::path(
    post,
    path = "/api-keys",
    operation_id = "createApiKey",
    tag = "apikeys",
    summary = "Create an API key; the secret is in this response only",
    description = "Needs an email OTP step-up within the last 5 minutes (SEC-9): 403 `STEP_UP_REQUIRED` otherwise.",
    security(("memberBearer" = [])),
    request_body = CreateApiKeyRequest,
    responses((status = 201, description = "Created", body = CreateApiKeyResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn create_api_key(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<CreateApiKeyRequest>,
) -> HttpResult<(StatusCode, Json<CreateApiKeyResponse>)> {
    // SEC-9: a stolen access token alone never mints a key.
    cases.guards().require_step_up(&auth.0).await?;
    let out = cases
        .create_api_key(CreateApiKeyInput {
            member_id: member_id(&auth)?,
            label: body.label,
            scopes: body.scopes.into_iter().map(Into::into).collect(),
            ip_allowlist: body.ip_allowlist.unwrap_or_default(),
        })
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreateApiKeyResponse {
            api_key: out.key.into(),
            secret_key: out.secret_key,
        }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/api-keys answers its contract and the problem codes"]
    fn create_api_key_http() {}
}
