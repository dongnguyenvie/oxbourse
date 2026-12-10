//! `downloadDataExport`: `POST /v1/me/data-exports/{id}/download` (ACC-143).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::ConsentedMember;
use crate::app::UseCases;

// The path of `downloadDataExport`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct DownloadDataExportPath {
    id: String,
}

// A storage URL valid 5 minutes (ACC-143).
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DownloadDataExportResponse {
    url: String,
}

#[utoipa::path(
    post,
    path = "/me/data-exports/{id}/download",
    operation_id = "downloadDataExport",
    tag = "users",
    summary = "A 5-minute download URL",
    security(("memberBearer" = [])),
    params(DownloadDataExportPath),
    responses((status = 200, description = "OK", body = DownloadDataExportResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn download_data_export(
    State(cases): State<Arc<UseCases>>,
    member: ConsentedMember,
    Path(path): Path<DownloadDataExportPath>,
) -> HttpResult<Json<DownloadDataExportResponse>> {
    let url = cases
        .download_data_export(&member.user_id, &path.id)
        .await?;
    Ok(Json(DownloadDataExportResponse { url }))
}
