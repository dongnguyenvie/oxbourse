//! `listFuturesOrderHistory`: `GET /v1/futures/orders`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{
    FuturesOrderBody, PageFuturesOrderBody, default_first, first, member_id, symbol,
};
use crate::app::UseCases;

// The query of `listFuturesOrderHistory`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListFuturesOrderHistoryQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// One market
    #[serde(default)]
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: Option<String>,
}

#[utoipa::path(
    get,
    path = "/futures/orders",
    operation_id = "listFuturesOrderHistory",
    tag = "futures",
    summary = "Every futures order of the member, newest first",
    security(("memberBearer" = [])),
    params(ListFuturesOrderHistoryQuery),
    responses(
        (status = 200, description = "OK", body = PageFuturesOrderBody),
        (status = 400, description = "A malformed `after`: INVALID_CURSOR", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn list_futures_order_history(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListFuturesOrderHistoryQuery>,
) -> HttpResult<Json<PageFuturesOrderBody>> {
    let symbol = symbol("query.symbol", q.symbol)?;
    let page = cases
        .list_futures_order_history(
            member_id(&auth)?,
            symbol.as_deref(),
            &PageInput {
                first: first(q.first)?,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageFuturesOrderBody {
        data: page.data.into_iter().map(FuturesOrderBody::from).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/orders answers its contract and the problem codes"]
    fn list_futures_order_history_http() {}
}
