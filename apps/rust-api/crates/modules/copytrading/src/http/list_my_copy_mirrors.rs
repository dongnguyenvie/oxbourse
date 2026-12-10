//! `listMyCopyMirrors`: `GET /v1/copy/follows/me/mirrors`.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::schemas::{invalid, member_id};
use crate::app::ListMyCopyMirrors;
use crate::app::UseCases;

// The query of `listMyCopyMirrors`.
#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query, rename_all = "camelCase")]
pub struct ListMyCopyMirrorsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// Only the copies of this portfolio
    #[serde(default)]
    portfolio_id: Option<Uuid>,
}

fn default_first() -> i64 {
    20
}

// One lead fill as mirrored into a copy wallet (CPY-23).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = CopyMirrorView)]
pub struct CopyMirrorBody {
    /// Digit string
    id: String,
    wallet_id: Uuid,
    portfolio_id: Uuid,
    symbol: String,
    /// The lead fill's side: `buy` or `sell`
    lead_side: String,
    /// `pending`, `placed`, `skipped_min_notional`, `skipped_margin`, `skipped_symbol`,
    /// `slippage_canceled` or `failed`
    status: String,
    /// Decimal string, set when a reducing order was placed
    reduce_quantity: Option<String>,
    /// Decimal string, set when an opening order was placed
    open_quantity: Option<String>,
    error: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<ListMyCopyMirrors> for CopyMirrorBody {
    fn from(m: ListMyCopyMirrors) -> Self {
        Self {
            id: m.id.to_string(),
            wallet_id: m.wallet_id,
            portfolio_id: m.portfolio_id,
            symbol: m.symbol,
            lead_side: m.lead_side,
            status: m.status,
            reduce_quantity: m.reduce_quantity,
            open_quantity: m.open_quantity,
            error: m.error,
            created_at: m.created_at,
        }
    }
}

// The response of `listMyCopyMirrors`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageCopyMirrorView)]
pub struct PageCopyMirrorBody {
    #[schema(nullable = true)]
    data: Vec<CopyMirrorBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/copy/follows/me/mirrors",
    operation_id = "listMyCopyMirrors",
    tag = "copytrading",
    summary = "My mirrored copies, newest first",
    security(("memberBearer" = [])),
    params(ListMyCopyMirrorsQuery),
    responses(
        (status = 200, description = "OK", body = PageCopyMirrorBody),
        (status = 400, description = "The cursor is malformed: INVALID_CURSOR", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn list_my_copy_mirrors(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListMyCopyMirrorsQuery>,
) -> HttpResult<Json<PageCopyMirrorBody>> {
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let page = cases
        .list_my_copy_mirrors(
            member_id(&auth)?,
            q.portfolio_id,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageCopyMirrorBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

// Tested over HTTP in `crates/app/tests/copytrading_flows.rs` (`mirrors_fixed_ratio_and_fixed_amount`, OXB-9.11).
