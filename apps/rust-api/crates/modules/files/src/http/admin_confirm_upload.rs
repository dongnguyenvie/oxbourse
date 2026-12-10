//! `adminConfirmUpload`: `POST /v1/admin/files/{id}/confirm`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{File, file_of};
use crate::app::UseCases;

// The path of `adminConfirmUpload`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminConfirmUploadPath {
    #[param(format = Uuid)]
    id: String,
}

// The response of `adminConfirmUpload`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminConfirmUploadResponse {
    file: File,
}

// ENG-605: the staff member who presigned the upload owns the row and confirms it.
#[utoipa::path(
    post,
    path = "/admin/files/{id}/confirm",
    operation_id = "adminConfirmUpload",
    tag = "admin-files",
    summary = "Confirm that the staff member's own upload finished",
    security(("adminBearer" = [])),
    params(AdminConfirmUploadPath),
    responses((status = 200, description = "OK", body = AdminConfirmUploadResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_confirm_upload(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    Path(path): Path<AdminConfirmUploadPath>,
) -> HttpResult<Json<AdminConfirmUploadResponse>> {
    let f = cases.confirm_file_upload(&path.id, &admin.admin_id).await?;
    Ok(Json(AdminConfirmUploadResponse {
        file: file_of(&cases, f),
    }))
}
