//! `adminCreateAsset`: `POST /v1/admin/assets`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{AdminAssetResponse, meta, require};
use crate::app::{AdminCreateAssetInput, UseCases};

// The body of `adminCreateAsset`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminCreateAssetRequest {
    /// Upper-case letters and digits, 2..12.
    #[schema(pattern = r"^[A-Z0-9]{2,12}$", examples("USDT"))]
    code: String,
    #[schema(min_length = 1, max_length = 64)]
    name: String,
    /// Ledger decimals, fixed for good (WAL-3).
    #[schema(minimum = 0, maximum = 36)]
    scale: i16,
}

#[utoipa::path(
    post,
    path = "/admin/assets",
    operation_id = "adminCreateAsset",
    tag = "admin-assets",
    summary = "Add an asset",
    security(("adminBearer" = [])),
    request_body = AdminCreateAssetRequest,
    responses((status = 201, description = "Created", body = AdminAssetResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_create_asset(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Json(body): Json<AdminCreateAssetRequest>,
) -> HttpResult<(StatusCode, Json<AdminAssetResponse>)> {
    let meta = meta(ctx);
    require(&cases, &admin, &meta, "adminCreateAsset").await?;
    let out = cases
        .admin_create_asset(
            &admin.admin_id,
            AdminCreateAssetInput {
                code: body.code,
                name: body.name,
                scale: body.scale,
            },
            meta,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(out.asset.into())))
}
