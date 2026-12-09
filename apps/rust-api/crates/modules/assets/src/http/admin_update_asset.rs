//! `adminUpdateAsset`: `PATCH /v1/admin/assets/{assetId}`.

use crate::domain::errors;
use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::schemas::{AdminAssetResponse, meta, require};
use crate::app::{AdminUpdateAssetInput, UseCases};

// The path of `adminUpdateAsset`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminUpdateAssetPath {
    #[serde(rename = "assetId")]
    asset_id: String,
}

// The body of `adminUpdateAsset`: an omitted field is left as is.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminUpdateAssetRequest {
    #[schema(min_length = 1, max_length = 64)]
    name: Option<String>,
    /// `false` hides the asset from members and stops new use of it.
    enabled: Option<bool>,
}

#[utoipa::path(
    patch,
    path = "/admin/assets/{assetId}",
    operation_id = "adminUpdateAsset",
    tag = "admin-assets",
    summary = "Rename or enable / disable an asset",
    security(("adminBearer" = [])),
    params(AdminUpdateAssetPath),
    request_body = AdminUpdateAssetRequest,
    responses((status = 200, description = "OK", body = AdminAssetResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_update_asset(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminUpdateAssetPath>,
    Json(body): Json<AdminUpdateAssetRequest>,
) -> HttpResult<Json<AdminAssetResponse>> {
    let meta = meta(ctx);
    require(&cases, &admin, &meta, "adminUpdateAsset").await?;
    if !ids::valid(&path.asset_id) {
        return Err(errors::asset_not_found().into());
    }
    let out = cases
        .admin_update_asset(
            &admin.admin_id,
            &path.asset_id,
            AdminUpdateAssetInput {
                name: body.name,
                enabled: body.enabled,
            },
            meta,
        )
        .await?;
    Ok(Json(out.asset.into()))
}
