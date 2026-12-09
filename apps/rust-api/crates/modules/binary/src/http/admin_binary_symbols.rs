//! `adminBinarySymbols`: `GET /v1/admin/binary/symbols` (XAD-23).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Serialize;
use utoipa::ToSchema;

use super::admin_schemas::{AdminSymbolBody, meta};
use crate::app::UseCases;

/// The symbols, by code.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminBinarySymbolsOutputBody {
    symbols: Vec<AdminSymbolBody>,
}

#[utoipa::path(
    get,
    path = "/admin/binary/symbols",
    operation_id = "adminBinarySymbols",
    tag = "admin-binary",
    summary = "Binary symbols with payout, limits and exposure",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = AdminBinarySymbolsOutputBody))
)]
pub(super) async fn admin_binary_symbols(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<AdminBinarySymbolsOutputBody>> {
    cases
        .permit(
            &admin,
            "adminBinarySymbols",
            PermissionKey::MetricsRead,
            &meta(ctx),
        )
        .await?;
    let symbols = cases.admin_binary_symbols().await?;
    Ok(Json(AdminBinarySymbolsOutputBody {
        symbols: symbols.into_iter().map(Into::into).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/binary/symbols answers its contract and permissions"]
    fn admin_binary_symbols_http() {}
}
