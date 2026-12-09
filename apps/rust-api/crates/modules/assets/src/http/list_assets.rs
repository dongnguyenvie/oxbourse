//! `listAssets`: `GET /v1/assets`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::AssetBody;
use crate::app::UseCases;

// The response of `listAssets`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ListAssetsOutputBody {
    assets: Vec<AssetBody>,
}

#[utoipa::path(
    get,
    path = "/assets",
    operation_id = "listAssets",
    tag = "assets",
    summary = "List the enabled assets with their networks",
    responses((status = 200, description = "OK", body = ListAssetsOutputBody))
)]
pub(super) async fn list_assets(
    State(cases): State<Arc<UseCases>>,
) -> HttpResult<Json<ListAssetsOutputBody>> {
    let out = cases.list_assets().await?;
    Ok(Json(ListAssetsOutputBody {
        assets: out.assets.into_iter().map(Into::into).collect(),
    }))
}
