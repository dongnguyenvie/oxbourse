//! `listMyLeadPortfolioOrderHistory`: `GET /v1/copy/lead-portfolios/me/orders`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::lead_desk_schemas::{OrderBody, symbol};
use super::schemas::{invalid, member_id};
use crate::app::UseCases;

// The query of `listMyLeadPortfolioOrderHistory`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyLeadPortfolioOrderHistoryQuery {
    /// One market; absent: all
    #[serde(default)]
    symbol: Option<String>,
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

// The response of `listMyLeadPortfolioOrderHistory`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageLeadPortfolioOrder)]
pub struct PageOrderHistoryBody {
    #[schema(nullable = true)]
    data: Vec<OrderBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/copy/lead-portfolios/me/orders",
    operation_id = "listMyLeadPortfolioOrderHistory",
    tag = "copytrading",
    summary = "My lead portfolio's orders, open and ended, newest first",
    security(("memberBearer" = [])),
    params(ListMyLeadPortfolioOrderHistoryQuery),
    responses(
        (status = 200, description = "OK", body = PageOrderHistoryBody),
        (status = 400, description = "The cursor is malformed: INVALID_CURSOR", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I have no lead portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn list_my_lead_portfolio_order_history(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListMyLeadPortfolioOrderHistoryQuery>,
) -> HttpResult<Json<PageOrderHistoryBody>> {
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let symbol = q.symbol.map(|s| symbol("query.symbol", s)).transpose()?;
    let page = cases
        .list_my_lead_portfolio_order_history(
            member_id(&auth)?,
            symbol.as_deref(),
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageOrderHistoryBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_desk_operations`, OXB-9.11).
