//! `listSpotMyTrades`: `GET /v1/spot/my-trades`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{PageSpotTradeBody, SpotTradeBody, default_first, first, member_id, symbol};
use crate::app::UseCases;

// The query of `listSpotMyTrades`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListSpotMyTradesQuery {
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
    path = "/spot/my-trades",
    operation_id = "listSpotMyTrades",
    tag = "spot",
    summary = "The member's spot fills, newest first",
    security(("memberBearer" = [])),
    params(ListSpotMyTradesQuery),
    responses((status = 200, description = "OK", body = PageSpotTradeBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn list_spot_my_trades(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListSpotMyTradesQuery>,
) -> HttpResult<Json<PageSpotTradeBody>> {
    let symbol = symbol("query.symbol", q.symbol)?;
    let page = cases
        .list_spot_my_trades(
            member_id(&auth)?,
            symbol.as_deref(),
            &PageInput {
                first: first(q.first)?,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageSpotTradeBody {
        data: page.data.into_iter().map(SpotTradeBody::from).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/spot/my-trades answers its contract and the problem codes"]
    fn list_spot_my_trades_http() {}
}
