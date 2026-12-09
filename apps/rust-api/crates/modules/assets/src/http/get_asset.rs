//! `getAsset`: `GET /v1/assets/{code}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::AssetBody;
use crate::app::UseCases;

// The path of `getAsset`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct GetAssetPath {
    code: String,
}

// The response of `getAsset`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GetAssetOutputBody {
    asset: AssetBody,
}

#[utoipa::path(
    get,
    path = "/assets/{code}",
    operation_id = "getAsset",
    tag = "assets",
    summary = "Get one enabled asset by code",
    params(GetAssetPath),
    responses((status = 200, description = "OK", body = GetAssetOutputBody))
)]
pub(super) async fn get_asset(
    State(cases): State<Arc<UseCases>>,
    Path(path): Path<GetAssetPath>,
) -> HttpResult<Json<GetAssetOutputBody>> {
    let out = cases.get_asset(&path.code).await?;
    Ok(Json(GetAssetOutputBody {
        asset: out.asset.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/assets/{code} answers its contract and the problem codes"]
    fn get_asset_http() {}
}
