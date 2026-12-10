//! `adminBinaryPool`: `GET /v1/admin/binary/pool` (XAD-10, XAD-25).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::admin_schemas::meta;
use crate::app::{PoolReport, PoolRow, UseCases};

// The query of `adminBinaryPool`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminBinaryPoolQuery {
    /// `real` (default) or `paper`
    #[serde(default)]
    book: Option<String>,
    /// Window on the settlement time, in days
    #[serde(default)]
    #[param(minimum = 1, maximum = 3660, default = 30)]
    days: Option<i64>,
}

/// One symbol's sums, minor units of the quote asset; `pnl` may be negative (`-120`).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminBinaryPoolSymbol)]
pub struct PoolSymbolBody {
    symbol: String,
    #[schema(format = Int64)]
    settled_orders: i64,
    settled_stake: String,
    paid_out: String,
    /// settledStake - paidOut: positive when the pool gained
    pnl: String,
    /// Stake of the orders still open
    open_stake: String,
}

impl From<&PoolRow> for PoolSymbolBody {
    fn from(r: &PoolRow) -> Self {
        Self {
            symbol: r.symbol.clone(),
            settled_orders: r.settled_orders,
            settled_stake: r.settled_stake.to_string(),
            paid_out: r.paid_out.to_string(),
            pnl: (r.settled_stake - r.paid_out).to_string(),
            open_stake: r.open_stake.to_string(),
        }
    }
}

/// The pool P&L per symbol and in total.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminBinaryPoolResponse {
    /// `real` or `paper`
    book: String,
    since: DateTime<Utc>,
    symbols: Vec<PoolSymbolBody>,
    total: PoolSymbolBody,
}

fn total(report: &PoolReport) -> PoolSymbolBody {
    let sum = report.rows.iter().fold(
        PoolRow {
            symbol: "ALL".to_owned(),
            settled_orders: 0,
            settled_stake: 0,
            paid_out: 0,
            open_stake: 0,
        },
        |mut acc, r| {
            acc.settled_orders += r.settled_orders;
            acc.settled_stake += r.settled_stake;
            acc.paid_out += r.paid_out;
            acc.open_stake += r.open_stake;
            acc
        },
    );
    (&sum).into()
}

#[utoipa::path(
    get,
    path = "/admin/binary/pool",
    operation_id = "adminBinaryPool",
    tag = "admin-binary",
    summary = "Binary pool P&L per symbol",
    security(("adminBearer" = [])),
    params(AdminBinaryPoolQuery),
    responses((status = 200, description = "OK", body = AdminBinaryPoolResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_binary_pool(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminBinaryPoolQuery>,
) -> HttpResult<Json<AdminBinaryPoolResponse>> {
    cases
        .permit(
            &admin,
            "adminBinaryPool",
            PermissionKey::MetricsRead,
            &meta(ctx),
        )
        .await?;
    let book = q.book.unwrap_or_else(|| "real".to_owned());
    let report = cases.admin_binary_pool(&book, q.days).await?;
    Ok(Json(AdminBinaryPoolResponse {
        book,
        since: report.since,
        symbols: report.rows.iter().map(Into::into).collect(),
        total: total(&report),
    }))
}

// Tested on the booted app in `crates/app/tests/binary_http.rs` (`admin_binary_pool_http`).
