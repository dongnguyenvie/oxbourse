//! `listSpotOrderHistory`: `GET /v1/spot/orders`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{PageSpotOrderBody, SpotOrderBody, default_first, first, member_id, symbol};
use crate::app::UseCases;

// The query of `listSpotOrderHistory`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListSpotOrderHistoryQuery {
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
    path = "/spot/orders",
    operation_id = "listSpotOrderHistory",
    tag = "spot",
    summary = "Every spot order of the member, newest first",
    security(("memberBearer" = [])),
    params(ListSpotOrderHistoryQuery),
    responses((status = 200, description = "OK", body = PageSpotOrderBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn list_spot_order_history(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListSpotOrderHistoryQuery>,
) -> HttpResult<Json<PageSpotOrderBody>> {
    let symbol = symbol("query.symbol", q.symbol)?;
    let page = cases
        .list_spot_order_history(
            member_id(&auth)?,
            symbol.as_deref(),
            &PageInput {
                first: first(q.first)?,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageSpotOrderBody {
        data: page.data.into_iter().map(SpotOrderBody::from).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/spot/orders answers its contract and the problem codes"]
    fn list_spot_order_history_http() {}
}
