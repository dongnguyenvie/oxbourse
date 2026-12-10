//! `adminListWithdrawals`: `GET /v1/admin/wallet/withdrawals` (XAD-30).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::WITHDRAW_APPROVE;
use super::schemas::{AdminWithdrawal, WithdrawalStatusChoice, invalid};
use crate::app::{AdminWithdrawalsInput, UseCases};

// The query of `adminListWithdrawals`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminListWithdrawalsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// Only withdrawals in this state (REQUESTED: the approval queue)
    #[serde(default)]
    #[param(inline)]
    status: Option<WithdrawalStatusChoice>,
}

fn default_first() -> i64 {
    20
}

// The response of `adminListWithdrawals`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminListWithdrawalsResponse {
    data: Vec<AdminWithdrawal>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/admin/wallet/withdrawals",
    operation_id = "adminListWithdrawals",
    tag = "admin-wallet",
    summary = "Withdrawals queue, oldest first",
    security(("adminBearer" = [])),
    params(AdminListWithdrawalsQuery),
    responses((status = 200, description = "OK", body = AdminListWithdrawalsResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_list_withdrawals(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminListWithdrawalsQuery>,
) -> HttpResult<Json<AdminListWithdrawalsResponse>> {
    cases
        .require(&admin, &ctx, "adminListWithdrawals", WITHDRAW_APPROVE)
        .await?;
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let page = cases
        .admin_withdrawals(&AdminWithdrawalsInput {
            status: q.status.map(Into::into),
            page: PageInput {
                first: q.first,
                after: q.after,
            },
        })
        .await?;
    Ok(Json(AdminListWithdrawalsResponse {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/wallet/withdrawals answers its contract and the problem codes"]
    fn admin_withdrawals_http() {}
}
