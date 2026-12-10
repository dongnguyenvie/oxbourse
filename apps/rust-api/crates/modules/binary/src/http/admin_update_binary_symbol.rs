//! `adminUpdateBinarySymbol`: `PATCH /v1/admin/binary/symbols/{id}` (XAD-24).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminSymbolBody, meta};
use crate::app::{SymbolEdit, UseCases};

// The path of `adminUpdateBinarySymbol`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminUpdateBinarySymbolPath {
    #[param(format = Uuid)]
    id: String,
}

/// The fields to change; the ones left out stay.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminUpdateBinarySymbolRequest {
    /// > 0 and <= 1, at most 4 decimals, e.g. `0.85`
    #[serde(default)]
    #[schema(nullable = false)]
    payout_rate: Option<String>,
    /// Minor units, digits, > 0
    #[serde(default)]
    #[schema(pattern = r"^[0-9]{1,38}$", nullable = false)]
    min_stake: Option<String>,
    /// Minor units, digits, >= minStake
    #[serde(default)]
    #[schema(pattern = r"^[0-9]{1,38}$", nullable = false)]
    max_stake: Option<String>,
    /// Minor units, digits
    #[serde(default)]
    #[schema(pattern = r"^[0-9]{1,38}$", nullable = false)]
    max_exposure: Option<String>,
    #[serde(default)]
    #[schema(nullable = false)]
    enabled: Option<bool>,
}

/// The symbol after the edit.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminUpdateBinarySymbolResponse {
    symbol: AdminSymbolBody,
}

#[utoipa::path(
    patch,
    path = "/admin/binary/symbols/{id}",
    operation_id = "adminUpdateBinarySymbol",
    tag = "admin-binary",
    summary = "Edit a binary symbol: payout, stake limits, exposure, enabled",
    security(("adminBearer" = [])),
    params(AdminUpdateBinarySymbolPath),
    request_body = AdminUpdateBinarySymbolRequest,
    responses((status = 200, description = "OK", body = AdminUpdateBinarySymbolResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_update_binary_symbol(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminUpdateBinarySymbolPath>,
    Json(body): Json<AdminUpdateBinarySymbolRequest>,
) -> HttpResult<Json<AdminUpdateBinarySymbolResponse>> {
    let meta = meta(ctx);
    cases
        .permit(
            &admin,
            "adminUpdateBinarySymbol",
            PermissionKey::ExchangeBinaryWrite,
            &meta,
        )
        .await?;
    let id = Uuid::parse_str(&path.id)
        .map_err(|_| oxb_kernel_core::AppError::not_found("symbol not found"))?;
    let symbol = cases
        .admin_update_binary_symbol(
            &admin.admin_id,
            id,
            SymbolEdit {
                payout_rate: body.payout_rate,
                min_stake: body.min_stake,
                max_stake: body.max_stake,
                max_exposure: body.max_exposure,
                enabled: body.enabled,
            },
            meta,
        )
        .await?;
    Ok(Json(AdminUpdateBinarySymbolResponse {
        symbol: symbol.into(),
    }))
}

// Tested on the booted app in `crates/app/tests/binary_http.rs` (`admin_update_binary_symbol_http`).
