//! `adminListBinaryRounds`: `GET /v1/admin/binary/rounds` (XAD-20, XAD-23).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::paging::first;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::admin_schemas::{AdminRoundBody, meta};
use crate::app::{RoundFilter, UseCases};

// The query of `adminListBinaryRounds`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminListBinaryRoundsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// Only the rounds of this symbol code
    #[serde(default)]
    symbol: Option<String>,
    /// Only the rounds in this status
    #[serde(default)]
    status: Option<String>,
}

use oxb_kernel_core::paging::default_first;

// The response of `adminListBinaryRounds`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminListBinaryRoundsResponse {
    data: Vec<AdminRoundBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/admin/binary/rounds",
    operation_id = "adminListBinaryRounds",
    tag = "admin-binary",
    summary = "Rounds newest first with prices, totals and settlement status",
    security(("adminBearer" = [])),
    params(AdminListBinaryRoundsQuery),
    responses((status = 200, description = "OK", body = AdminListBinaryRoundsResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_list_binary_rounds(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminListBinaryRoundsQuery>,
) -> HttpResult<Json<AdminListBinaryRoundsResponse>> {
    cases
        .permit(
            &admin,
            "adminListBinaryRounds",
            PermissionKey::MetricsRead,
            &meta(ctx),
        )
        .await?;
    let first = first(q.first)?;
    let page = cases
        .admin_binary_rounds(
            RoundFilter {
                symbol: q.symbol.filter(|s| !s.is_empty()),
                status: q.status.filter(|s| !s.is_empty()),
            },
            PageInput {
                first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(AdminListBinaryRoundsResponse {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

// Tested on the booted app in `crates/app/tests/binary_http.rs` (`admin_binary_rounds_http`).
