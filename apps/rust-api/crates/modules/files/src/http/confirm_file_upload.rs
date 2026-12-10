//! `confirmFileUpload`: `POST /v1/files/{id}/confirm`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{File, file_of};
use crate::app::UseCases;

// The path of `confirmFileUpload`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct ConfirmFileUploadPath {
    #[param(format = Uuid)]
    id: String,
}

// The response of `confirmFileUpload`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmFileUploadResponse {
    file: File,
}

#[utoipa::path(
    post,
    path = "/files/{id}/confirm",
    operation_id = "confirmFileUpload",
    tag = "files",
    summary = "Confirm that the bytes were uploaded",
    security(("memberBearer" = [])),
    params(ConfirmFileUploadPath),
    responses((status = 200, description = "OK", body = ConfirmFileUploadResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn confirm_file_upload(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<ConfirmFileUploadPath>,
) -> HttpResult<Json<ConfirmFileUploadResponse>> {
    let f = cases.confirm_file_upload(&path.id, &member.user_id).await?;
    Ok(Json(ConfirmFileUploadResponse {
        file: file_of(&cases, f),
    }))
}
