//! `adminLedgerAdjustments`: `GET /v1/admin/ledger/adjustments` (XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::{PageAdjustmentBody, StatusChoice, meta};
use super::schemas::{given, invalid, uuid};
use crate::app::{AdjustmentsFilter, UseCases};

// The query of `adminLedgerAdjustments`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminLedgerAdjustmentsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    #[serde(default)]
    #[param(inline)]
    status: Option<StatusChoice>,
    #[serde(default, rename = "memberId")]
    #[param(format = Uuid)]
    member_id: Option<String>,
}

use oxb_kernel_core::paging::default_first;

#[utoipa::path(
    get,
    path = "/admin/ledger/adjustments",
    operation_id = "adminLedgerAdjustments",
    tag = "admin-ledger",
    summary = "Four-eyes adjustments, newest first",
    security(("adminBearer" = [])),
    params(AdminLedgerAdjustmentsQuery),
    responses((status = 200, description = "OK", body = PageAdjustmentBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_ledger_adjustments(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminLedgerAdjustmentsQuery>,
) -> HttpResult<Json<PageAdjustmentBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminLedgerAdjustments",
            PermissionKey::ExchangeLedgerRead,
        )
        .await?;
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let filter = AdjustmentsFilter {
        status: q.status.map(Into::into),
        member_id: given(q.member_id)
            .map(|m| uuid("query.memberId", &m))
            .transpose()?,
    };
    let page = cases
        .ledger_adjustments(
            &filter,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageAdjustmentBody::of(page)))
}
