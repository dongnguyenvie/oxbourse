//! `adminAssets`: `GET /v1/admin/assets`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::{AssetBody, meta, require};
use crate::app::UseCases;

// The response of `adminAssets`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminAssetsOutputBody {
    assets: Vec<AssetBody>,
}

#[utoipa::path(
    get,
    path = "/admin/assets",
    operation_id = "adminAssets",
    tag = "admin-assets",
    summary = "List every asset with its networks, enabled or not",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = AdminAssetsOutputBody))
)]
pub(super) async fn admin_assets(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<AdminAssetsOutputBody>> {
    require(&cases, &admin, &meta(ctx), "adminAssets").await?;
    let out = cases.admin_assets().await?;
    Ok(Json(AdminAssetsOutputBody {
        assets: out.assets.into_iter().map(Into::into).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/assets answers its contract and the problem codes"]
    fn admin_assets_http() {}
}
