//! `listApiKeys`: `GET /v1/api-keys`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{ApiKeyBody, PageApiKeyBody, default_first, first, member_id};
use crate::app::UseCases;

// The query of `listApiKeys`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListApiKeysQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api-keys",
    operation_id = "listApiKeys",
    tag = "apikeys",
    summary = "The member's live API keys, newest first, without secret",
    security(("memberBearer" = [])),
    params(ListApiKeysQuery),
    responses((status = 200, description = "OK", body = PageApiKeyBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn list_api_keys(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListApiKeysQuery>,
) -> HttpResult<Json<PageApiKeyBody>> {
    let page = cases
        .list_api_keys(
            member_id(&auth)?,
            &PageInput {
                first: first(q.first)?,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageApiKeyBody {
        data: page.data.into_iter().map(ApiKeyBody::from).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/api-keys answers its contract and the problem codes"]
    fn list_api_keys_http() {}
}
