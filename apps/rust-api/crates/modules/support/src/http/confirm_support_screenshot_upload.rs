//! `confirmSupportScreenshotUpload`: `POST /v1/support-requests/screenshots/{id}/confirm`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::SupportFile;
use crate::app::UseCases;

// The path of `confirmSupportScreenshotUpload`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct ConfirmSupportScreenshotUploadPath {
    #[param(format = Uuid)]
    id: String,
}

// The response of `confirmSupportScreenshotUpload`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmSupportScreenshotUploadResponse {
    file: SupportFile,
}

#[utoipa::path(
    post,
    path = "/support-requests/screenshots/{id}/confirm",
    operation_id = "confirmSupportScreenshotUpload",
    tag = "support",
    summary = "Confirm the screenshot upload",
    security(("memberBearer" = [])),
    params(ConfirmSupportScreenshotUploadPath),
    responses((status = 200, description = "OK", body = ConfirmSupportScreenshotUploadResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn confirm_support_screenshot_upload(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<ConfirmSupportScreenshotUploadPath>,
) -> HttpResult<Json<ConfirmSupportScreenshotUploadResponse>> {
    let f = cases
        .confirm_support_screenshot_upload(&member.user_id, &path.id)
        .await?;
    Ok(Json(ConfirmSupportScreenshotUploadResponse {
        file: f.into(),
    }))
}
