//! `listFuturesMyTrades`: `GET /v1/futures/my-trades`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{
    FuturesTradeBody, PageFuturesTradeBody, default_first, first, member_id, symbol,
};
use crate::app::UseCases;

// The query of `listFuturesMyTrades`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListFuturesMyTradesQuery {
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
    path = "/futures/my-trades",
    operation_id = "listFuturesMyTrades",
    tag = "futures",
    summary = "The member's futures fills, newest first",
    security(("memberBearer" = [])),
    params(ListFuturesMyTradesQuery),
    responses(
        (status = 200, description = "OK", body = PageFuturesTradeBody),
        (status = 400, description = "A malformed `after`: INVALID_CURSOR", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn list_futures_my_trades(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListFuturesMyTradesQuery>,
) -> HttpResult<Json<PageFuturesTradeBody>> {
    let symbol = symbol("query.symbol", q.symbol)?;
    let page = cases
        .list_futures_my_trades(
            member_id(&auth)?,
            symbol.as_deref(),
            &PageInput {
                first: first(q.first)?,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageFuturesTradeBody {
        data: page.data.into_iter().map(FuturesTradeBody::from).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/my-trades answers its contract and the problem codes"]
    fn list_futures_my_trades_http() {}
}
