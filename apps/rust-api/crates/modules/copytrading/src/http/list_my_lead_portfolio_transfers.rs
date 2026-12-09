//! `listMyLeadPortfolioTransfers`: `GET /v1/copy/lead-portfolio/me/transfers`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::lead_desk_schemas::TransferBody;
use super::schemas::{invalid, member_id};
use crate::app::UseCases;

// The query of `listMyLeadPortfolioTransfers`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyLeadPortfolioTransfersQuery {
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

// The response of `listMyLeadPortfolioTransfers`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageLeadPortfolioTransfer)]
pub struct PageTransferBody {
    #[schema(nullable = true)]
    data: Vec<TransferBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/copy/lead-portfolio/me/transfers",
    operation_id = "listMyLeadPortfolioTransfers",
    tag = "copytrading",
    summary = "My transfers into and out of my lead portfolio, newest first",
    security(("memberBearer" = [])),
    params(ListMyLeadPortfolioTransfersQuery),
    responses((status = 200, description = "OK", body = PageTransferBody))
)]
pub(super) async fn list_my_lead_portfolio_transfers(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListMyLeadPortfolioTransfersQuery>,
) -> HttpResult<Json<PageTransferBody>> {
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let page = cases
        .list_my_lead_portfolio_transfers(
            member_id(&auth)?,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageTransferBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/copy/lead-portfolio/me/transfers answers its contract and the problem codes"]
    fn list_my_lead_portfolio_transfers_http() {}
}
