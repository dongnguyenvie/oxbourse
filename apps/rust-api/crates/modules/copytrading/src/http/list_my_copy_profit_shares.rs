//! `listMyCopyProfitShares`: `GET /v1/copy/profit-shares/me`.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::schemas::{invalid, member_id};
use crate::app::ListMyCopyProfitShares;
use crate::app::UseCases;

// The query of `listMyCopyProfitShares`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyCopyProfitSharesQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// `copier` (default): shares paid; `lead`: shares earned
    #[serde(default)]
    role: Option<String>,
}

fn default_first() -> i64 {
    20
}

// One profit-share settlement of a copy wallet (CPY-31, CPY-33).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = CopyProfitShareView)]
pub struct CopyProfitShareBody {
    id: Uuid,
    wallet_id: Uuid,
    portfolio_id: Uuid,
    portfolio_nickname: String,
    /// `YYYY-MM-DD`, `close-<walletId>` or `detach-<walletId>`
    period: String,
    rate_bps: i32,
    /// Minor units of USDT, an integer in a string
    profit: String,
    /// Minor units of USDT, an integer in a string
    share: String,
    created_at: DateTime<Utc>,
}

impl From<ListMyCopyProfitShares> for CopyProfitShareBody {
    fn from(s: ListMyCopyProfitShares) -> Self {
        Self {
            id: s.id,
            wallet_id: s.wallet_id,
            portfolio_id: s.portfolio_id,
            portfolio_nickname: s.portfolio_nickname,
            period: s.period,
            rate_bps: s.rate_bps,
            profit: s.profit.to_string(),
            share: s.share.to_string(),
            created_at: s.created_at,
        }
    }
}

// The response of `listMyCopyProfitShares`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageCopyProfitShareView)]
pub struct PageCopyProfitShareBody {
    #[schema(nullable = true)]
    data: Vec<CopyProfitShareBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/copy/profit-shares/me",
    operation_id = "listMyCopyProfitShares",
    tag = "copytrading",
    summary = "My profit shares paid or earned, newest first",
    security(("memberBearer" = [])),
    params(ListMyCopyProfitSharesQuery),
    responses(
        (status = 200, description = "OK", body = PageCopyProfitShareBody),
        (status = 400, description = "The cursor is malformed: INVALID_CURSOR", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn list_my_copy_profit_shares(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListMyCopyProfitSharesQuery>,
) -> HttpResult<Json<PageCopyProfitShareBody>> {
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let as_lead = match q.role.as_deref().unwrap_or("copier") {
        "copier" => false,
        "lead" => true,
        _ => return Err(invalid("query.role", "expected copier or lead").into()),
    };
    let page = cases
        .list_my_copy_profit_shares(
            member_id(&auth)?,
            as_lead,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageCopyProfitShareBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

// Tested over HTTP in `crates/app/tests/copytrading_flows.rs` (`profit_share_with_a_high_water_mark`, OXB-9.11).
