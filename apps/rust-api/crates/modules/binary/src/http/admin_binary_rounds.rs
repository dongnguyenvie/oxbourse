//! `adminBinaryRounds`: `GET /v1/admin/binary/rounds` (XAD-20, XAD-23).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::admin_schemas::{AdminRoundBody, meta};
use crate::app::{RoundFilter, UseCases};

// The query of `adminBinaryRounds`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminBinaryRoundsQuery {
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

fn default_first() -> i64 {
    20
}

// The response of `adminBinaryRounds`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminBinaryRoundsOutputBody {
    data: Vec<AdminRoundBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/admin/binary/rounds",
    operation_id = "adminBinaryRounds",
    tag = "admin-binary",
    summary = "Rounds newest first with prices, totals and settlement status",
    security(("adminBearer" = [])),
    params(AdminBinaryRoundsQuery),
    responses((status = 200, description = "OK", body = AdminBinaryRoundsOutputBody))
)]
pub(super) async fn admin_binary_rounds(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminBinaryRoundsQuery>,
) -> HttpResult<Json<AdminBinaryRoundsOutputBody>> {
    cases
        .permit(
            &admin,
            "adminBinaryRounds",
            PermissionKey::MetricsRead,
            &meta(ctx),
        )
        .await?;
    let page = cases
        .admin_binary_rounds(
            RoundFilter {
                symbol: q.symbol.filter(|s| !s.is_empty()),
                status: q.status.filter(|s| !s.is_empty()),
            },
            PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(AdminBinaryRoundsOutputBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/binary/rounds answers its contract and filters"]
    fn admin_binary_rounds_http() {}
}
