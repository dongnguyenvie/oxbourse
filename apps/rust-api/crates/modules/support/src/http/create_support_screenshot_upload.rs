//! `createSupportScreenshotUpload`: `POST /v1/support-requests/screenshots`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{UploadStruct, invalid};
use crate::app::{ScreenshotUploadInput, UseCases};
use crate::domain::SCREENSHOT_MAX_BYTES;

// The content types a screenshot may have.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum ContentTypeChoice {
    #[serde(rename = "image/jpeg")]
    Jpeg,
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/webp")]
    Webp,
    #[serde(rename = "image/heic")]
    Heic,
}

impl ContentTypeChoice {
    fn as_str(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
            Self::Heic => "image/heic",
        }
    }
}

// The body of `createSupportScreenshotUpload`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSupportScreenshotUploadRequest {
    #[schema(min_length = 1, max_length = 255)]
    filename: String,
    #[schema(inline)]
    content_type: ContentTypeChoice,
    /// Bytes, at most 5 MB
    #[schema(format = Int64, minimum = 1, maximum = 5242880)]
    file_size: i64,
}

// The response of `createSupportScreenshotUpload`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateSupportScreenshotUploadResponse {
    upload: UploadStruct,
}

#[utoipa::path(
    post,
    path = "/support-requests/screenshots",
    operation_id = "createSupportScreenshotUpload",
    tag = "support",
    summary = "Presign a private screenshot upload",
    security(("memberBearer" = [])),
    request_body = CreateSupportScreenshotUploadRequest,
    responses((status = 201, description = "Created", body = CreateSupportScreenshotUploadResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn create_support_screenshot_upload(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<CreateSupportScreenshotUploadRequest>,
) -> HttpResult<(StatusCode, Json<CreateSupportScreenshotUploadResponse>)> {
    let n = body.filename.chars().count();
    if n < 1 {
        return Err(invalid("body.filename", "expected length >= 1").into());
    }
    if n > 255 {
        return Err(invalid("body.filename", "expected length <= 255").into());
    }
    if body.file_size < 1 {
        return Err(invalid("body.fileSize", "expected number >= 1").into());
    }
    if body.file_size > SCREENSHOT_MAX_BYTES {
        return Err(invalid("body.fileSize", "expected number <= 5242880").into());
    }
    let u = cases
        .create_support_screenshot_upload(
            &member.user_id,
            ScreenshotUploadInput {
                filename: body.filename,
                content_type: body.content_type.as_str().to_owned(),
                file_size: body.file_size,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreateSupportScreenshotUploadResponse { upload: u.into() }),
    ))
}
