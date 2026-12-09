//! `adminReconciliationRuns`: `GET /v1/admin/ledger/reconciliation-runs` (LED-50, XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::{PageReconciliationRunBody, meta};
use super::schemas::invalid;
use crate::app::UseCases;

// The query of `adminReconciliationRuns`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminReconciliationRunsQuery {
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

#[utoipa::path(
    get,
    path = "/admin/ledger/reconciliation-runs",
    operation_id = "adminReconciliationRuns",
    tag = "admin-ledger",
    summary = "Reconciliation runs, newest first",
    security(("adminBearer" = [])),
    params(AdminReconciliationRunsQuery),
    responses((status = 200, description = "OK", body = PageReconciliationRunBody))
)]
pub(super) async fn admin_reconciliation_runs(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminReconciliationRunsQuery>,
) -> HttpResult<Json<PageReconciliationRunBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminReconciliationRuns",
            PermissionKey::ExchangeLedgerRead,
        )
        .await?;
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let page = cases
        .reconciliation_runs(&PageInput {
            first: q.first,
            after: q.after,
        })
        .await?;
    Ok(Json(PageReconciliationRunBody::of(page)))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: http: GET /v1/admin/ledger/reconciliation-runs pages newest first"]
    fn admin_reconciliation_runs_http() {}
}
