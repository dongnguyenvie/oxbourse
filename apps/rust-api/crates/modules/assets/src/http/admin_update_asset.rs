//! `adminUpdateAsset`: `PATCH /v1/admin/assets/{assetId}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::schemas::{AdminAssetOutputBody, meta, require};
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
pub struct AdminUpdateAssetInputBody {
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
    request_body = AdminUpdateAssetInputBody,
    responses((status = 200, description = "OK", body = AdminAssetOutputBody))
)]
pub(super) async fn admin_update_asset(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminUpdateAssetPath>,
    Json(body): Json<AdminUpdateAssetInputBody>,
) -> HttpResult<Json<AdminAssetOutputBody>> {
    let meta = meta(ctx);
    require(&cases, &admin, &meta, "adminUpdateAsset").await?;
    if !ids::valid(&path.asset_id) {
        return Err(AppError::not_found("asset not found").into());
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

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: PATCH /v1/admin/assets/{assetId} answers its contract and the problem codes"]
    fn admin_update_asset_http() {}
}
