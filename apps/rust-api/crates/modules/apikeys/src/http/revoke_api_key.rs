//! `revokeApiKey`: `DELETE /v1/api-keys/{id}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, OkResponse, Path};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use super::schemas::{invalid, member_id};
use crate::app::UseCases;

// The path of `revokeApiKey`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct RevokeApiKeyPath {
    /// The key's id
    #[param(format = "uuid")]
    id: String,
}

#[utoipa::path(
    delete,
    path = "/api-keys/{id}",
    operation_id = "revokeApiKey",
    tag = "apikeys",
    summary = "Revoke an API key for good",
    security(("memberBearer" = [])),
    params(RevokeApiKeyPath),
    responses((status = 200, description = "OK", body = OkResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn revoke_api_key(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(path): Path<RevokeApiKeyPath>,
) -> HttpResult<Json<OkResponse>> {
    let id: Uuid = path
        .id
        .parse()
        .map_err(|_| invalid("path.id", "expected a uuid"))?;
    cases.revoke_api_key(member_id(&auth)?, id).await?;
    Ok(Json(OkResponse::new(true)))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: DELETE /v1/api-keys/{id} answers its contract and the problem codes"]
    fn revoke_api_key_http() {}
}
