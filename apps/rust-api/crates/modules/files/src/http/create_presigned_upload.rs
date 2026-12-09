//! `createPresignedUpload`: `POST /v1/files/uploads`.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{AdminAuth, HttpResult, Json};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{FeatureChoice, File, file_of};
use crate::app::{PresignInput, UseCases};
use crate::domain::UPLOAD_MAX_BYTES;

// The body of `createPresignedUpload`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreatePresignedUploadRequest {
    #[schema(min_length = 1, max_length = 255)]
    filename: String,
    #[schema(pattern = r"^[a-zA-Z0-9/_-]{1,100}$", nullable = false)]
    folder: Option<String>,
    content_type: String,
    /// Bytes
    #[schema(format = Int64, minimum = 1, maximum = 20971520)]
    file_size: i64,
    #[schema(inline)]
    feature_type: FeatureChoice,
    #[serde(default)]
    #[schema(nullable = false)]
    is_public: Option<bool>,
    /// Seconds the upload URL lives
    #[schema(format = Int64, minimum = 60, maximum = 3600, nullable = false)]
    expires_in: Option<i64>,
}

// A presigned direct upload.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresignedUpload {
    file: File,
    upload_url: String,
    method: String,
    /// Headers the PUT must carry
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(nullable = false)]
    headers: BTreeMap<String, String>,
    #[schema(format = Int64)]
    expires_in: i64,
    expires_at: DateTime<Utc>,
}

// The response of `createPresignedUpload`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePresignedUploadResponse {
    upload: PresignedUpload,
}

use oxb_kernel_core::validate::invalid;

fn folder_ok(s: &str) -> bool {
    let n = s.chars().count();
    (1..=100).contains(&n)
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-'))
}

// ENG-70: the generic upload accepts only an admin principal; members upload through their
// feature's own operation, which fixes the feature type.
#[utoipa::path(
    post,
    path = "/files/uploads",
    operation_id = "createPresignedUpload",
    tag = "files",
    summary = "Presign a direct upload",
    security(("adminBearer" = [])),
    request_body = CreatePresignedUploadRequest,
    responses((status = 201, description = "Created", body = CreatePresignedUploadResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn create_presigned_upload(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    Json(body): Json<CreatePresignedUploadRequest>,
) -> HttpResult<(StatusCode, Json<CreatePresignedUploadResponse>)> {
    let n = body.filename.chars().count();
    if n < 1 {
        return Err(invalid("body.filename", "expected length >= 1").into());
    }
    if n > 255 {
        return Err(invalid("body.filename", "expected length <= 255").into());
    }
    if let Some(f) = &body.folder
        && !folder_ok(f)
    {
        return Err(invalid(
            "body.folder",
            "expected string to match pattern ^[a-zA-Z0-9/_-]{1,100}$",
        )
        .into());
    }
    if body.file_size < 1 {
        return Err(invalid("body.fileSize", "expected number >= 1").into());
    }
    if body.file_size > UPLOAD_MAX_BYTES {
        return Err(invalid("body.fileSize", "expected number <= 20971520").into());
    }
    if let Some(e) = body.expires_in
        && !(60..=3600).contains(&e)
    {
        return Err(invalid("body.expiresIn", "expected number between 60 and 3600").into());
    }
    let p = cases
        .create_presigned_upload(
            &admin.admin_id,
            PresignInput {
                filename: body.filename,
                folder: body.folder.unwrap_or_default(),
                content_type: body.content_type,
                file_size: body.file_size,
                feature_type: body.feature_type.into(),
                is_public: body.is_public.unwrap_or(false),
                expires_in: body.expires_in.unwrap_or(0),
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatePresignedUploadResponse {
            upload: PresignedUpload {
                file: file_of(&cases, p.file),
                upload_url: p.upload_url,
                method: p.method,
                headers: p.headers,
                expires_in: p.expires_in,
                expires_at: p.expires_at,
            },
        }),
    ))
}
