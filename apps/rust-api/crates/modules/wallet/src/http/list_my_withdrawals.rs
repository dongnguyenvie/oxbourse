//! `listMyWithdrawals`: `GET /v1/wallet/withdrawals`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{Withdrawal, invalid};
use crate::app::UseCases;

// The query of `listMyWithdrawals`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyWithdrawalsQuery {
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

// The response of `listMyWithdrawals`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListMyWithdrawalsResponse {
    data: Vec<Withdrawal>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/wallet/withdrawals",
    operation_id = "listMyWithdrawals",
    tag = "wallet",
    summary = "My withdrawals, newest first",
    security(("memberBearer" = [])),
    params(ListMyWithdrawalsQuery),
    responses((status = 200, description = "OK", body = ListMyWithdrawalsResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn list_my_withdrawals(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Query(q): Query<ListMyWithdrawalsQuery>,
) -> HttpResult<Json<ListMyWithdrawalsResponse>> {
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let page = cases
        .my_withdrawals(
            &member.user_id,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(ListMyWithdrawalsResponse {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/wallet/withdrawals answers its contract and the problem codes"]
    fn my_withdrawals_http() {}
}
