//! `linkGoogleIdentity`: `POST /v1/me/identities/google`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{ConsentedMember, IdentityResponse};
use crate::app::UseCases;

// A Google id token.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkGoogleIdentityRequest {
    id_token: String,
}

#[utoipa::path(
    post,
    path = "/me/identities/google",
    operation_id = "linkGoogleIdentity",
    tag = "users",
    summary = "Link Google",
    security(("memberBearer" = [])),
    request_body = LinkGoogleIdentityRequest,
    responses((status = 200, description = "OK", body = IdentityResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn link_google_identity(
    State(cases): State<Arc<UseCases>>,
    member: ConsentedMember,
    Json(body): Json<LinkGoogleIdentityRequest>,
) -> HttpResult<Json<IdentityResponse>> {
    let i = cases
        .link_google_identity(&member.user_id, &body.id_token)
        .await?;
    Ok(Json(i.into()))
}
