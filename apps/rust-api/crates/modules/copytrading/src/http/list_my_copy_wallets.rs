//! `listMyCopyWallets`: `GET /v1/copy/follows/me`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::copy_wallet_schemas::CopyWalletBody;
use super::schemas::{invalid, member_id};
use crate::app::UseCases;

const FIRST_MAX: i64 = 100;

// The query of `listMyCopyWallets`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyCopyWalletsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
}

fn default_first() -> i64 {
    20
}

// The response of `listMyCopyWallets`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageCopyWalletView)]
pub struct PageCopyWalletBody {
    #[schema(nullable = true)]
    data: Vec<CopyWalletBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/copy/follows/me",
    operation_id = "listMyCopyWallets",
    tag = "copytrading",
    summary = "My copy wallets, newest first",
    security(("memberBearer" = [])),
    params(ListMyCopyWalletsQuery),
    responses(
        (status = 200, description = "OK", body = PageCopyWalletBody),
        (status = 400, description = "The cursor is malformed: INVALID_CURSOR", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs cannot be reached: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn list_my_copy_wallets(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListMyCopyWalletsQuery>,
) -> HttpResult<Json<PageCopyWalletBody>> {
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let page = cases
        .list_my_copy_wallets(
            member_id(&auth)?,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageCopyWalletBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`copy_wallet_lifecycle`, OXB-9.11).
