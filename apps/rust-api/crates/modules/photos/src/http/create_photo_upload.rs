//! `createPhotoUpload`: `POST /v1/photos/uploads`.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::invalid;
use crate::app::{CreatePhotoUploadInput as CreateCase, UseCases};
use crate::domain::{PHOTO_CONTENT_TYPES, PHOTO_MAX_BYTES};

fn content_type_schema() -> utoipa::openapi::Object {
    use utoipa::openapi::{ObjectBuilder, Type};
    ObjectBuilder::new()
        .schema_type(Type::String)
        .enum_values(Some([
            "image/heic",
            "image/jpeg",
            "image/png",
            "image/webp",
        ]))
        .build()
}

// The body of `createPhotoUpload`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreatePhotoUploadInput {
    #[schema(schema_with = content_type_schema)]
    content_type: String,
    #[schema(format = Int64, minimum = 1, maximum = 10485760)]
    size_bytes: i64,
}

// The response of `createPhotoUpload`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateUploadOutput {
    /// Pass back to confirmPhotoUpload after the PUT succeeds
    #[schema(format = Uuid)]
    upload_id: String,
    /// Presigned PUT URL; send the same Content-Type and Content-Length
    url: String,
    /// Headers the PUT must carry
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(nullable = false)]
    headers: BTreeMap<String, String>,
    expires_at: DateTime<Utc>,
}

#[utoipa::path(
    post,
    path = "/photos/uploads",
    operation_id = "createPhotoUpload",
    tag = "photos",
    summary = "Step 1: a presigned PUT URL for a new photo (PHO-1..3)",
    security(("memberBearer" = [])),
    request_body = CreatePhotoUploadInput,
    responses((status = 200, description = "OK", body = CreateUploadOutput))
)]
pub(super) async fn create_photo_upload(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<CreatePhotoUploadInput>,
) -> HttpResult<Json<CreateUploadOutput>> {
    if !PHOTO_CONTENT_TYPES
        .iter()
        .any(|(t, _)| *t == body.content_type)
    {
        return Err(invalid(
            "body.contentType",
            "expected value to be one of \"image/jpeg, image/png, image/webp, image/heic\"",
        )
        .into());
    }
    if body.size_bytes < 1 {
        return Err(invalid("body.sizeBytes", "expected number >= 1").into());
    }
    if body.size_bytes > PHOTO_MAX_BYTES {
        return Err(invalid("body.sizeBytes", "expected number <= 10485760").into());
    }
    let up = cases
        .create_photo_upload(
            &member.user_id,
            CreateCase {
                content_type: body.content_type,
                size_bytes: body.size_bytes,
            },
        )
        .await?;
    Ok(Json(CreateUploadOutput {
        upload_id: up.upload_id,
        url: up.url,
        headers: up.headers,
        expires_at: up.expires_at,
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::app::testing::Harness;
    use crate::http::testcall::on;

    #[tokio::test]
    async fn create_photo_upload_http() {
        let Some(h) = Harness::with_db() else { return };
        let me = h.visible_member();
        let post = |body| on(&h, "POST", "/v1/photos/uploads", Some(&me), Some(body));
        let (s, _) = on(
            &h,
            "POST",
            "/v1/photos/uploads",
            None,
            Some(json!({"contentType": "image/png", "sizeBytes": 10})),
        )
        .await;
        assert_eq!(s, 401);
        for body in [
            json!({"contentType": "image/gif", "sizeBytes": 10}),
            json!({"contentType": "image/png", "sizeBytes": 0}),
            json!({"contentType": "image/png", "sizeBytes": 10485761}),
        ] {
            let (s, b) = post(body.clone()).await;
            assert_eq!(s, 422, "{body} {b}");
        }
        let (s, b) = post(json!({"contentType": "image/png", "sizeBytes": 10, "x": 1})).await;
        assert!(s == 400 || s == 422, "{s} {b}");
        let (s, b) = post(json!({"contentType": "image/webp", "sizeBytes": 2048})).await;
        assert_eq!(s, 200, "{b}");
        for k in ["uploadId", "url", "expiresAt"] {
            assert!(b.get(k).is_some(), "{k}");
        }
        for i in 0..9 {
            h.photo(&me, i);
        }
        let (s, b) = post(json!({"contentType": "image/png", "sizeBytes": 10})).await;
        assert_eq!((s, b["code"].as_str()), (400, Some("PHOTOS_MAX")));
    }
}
