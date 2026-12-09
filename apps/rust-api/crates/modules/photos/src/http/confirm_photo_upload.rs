//! `confirmPhotoUpload`: `POST /v1/photos`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{Photo, check_uuid, invalid};
use crate::app::{ConfirmPhotoUploadInput as ConfirmCase, UseCases};

// The body of `confirmPhotoUpload`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfirmPhotoUploadInput {
    #[schema(format = Uuid)]
    upload_id: String,
    #[schema(format = Int64, minimum = 1, maximum = 20000)]
    width: i64,
    #[schema(format = Int64, minimum = 1, maximum = 20000)]
    height: i64,
    /// Intended 0-based slot; later photos shift down. Omitted or too large means last, so
    /// parallel uploads keep their order
    #[serde(default)]
    #[schema(format = Int64, minimum = 0, maximum = 8, nullable = false)]
    position: Option<i64>,
}

// The response of `confirmPhotoUpload`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PhotoOutput {
    photo: Photo,
}

#[utoipa::path(
    post,
    path = "/photos",
    operation_id = "confirmPhotoUpload",
    tag = "photos",
    summary = "Step 2: after the PUT, creates the photo at its slot. Idempotent",
    security(("memberBearer" = [])),
    request_body = ConfirmPhotoUploadInput,
    responses((status = 200, description = "OK", body = PhotoOutput))
)]
pub(super) async fn confirm_photo_upload(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<ConfirmPhotoUploadInput>,
) -> HttpResult<Json<PhotoOutput>> {
    check_uuid("body.uploadId", &body.upload_id)?;
    for (name, v) in [("width", body.width), ("height", body.height)] {
        if v < 1 {
            return Err(invalid(&format!("body.{name}"), "expected number >= 1").into());
        }
        if v > 20000 {
            return Err(invalid(&format!("body.{name}"), "expected number <= 20000").into());
        }
    }
    if let Some(p) = body.position {
        if p < 0 {
            return Err(invalid("body.position", "expected number >= 0").into());
        }
        if p > 8 {
            return Err(invalid("body.position", "expected number <= 8").into());
        }
    }
    let photo = cases
        .confirm_photo_upload(
            &member.user_id,
            ConfirmCase {
                upload_id: body.upload_id,
                width: body.width,
                height: body.height,
                position: body.position,
            },
        )
        .await?;
    Ok(Json(PhotoOutput {
        photo: photo.into(),
    }))
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::FileFeatureType;
    use serde_json::json;

    use crate::app::testing::Harness;
    use crate::http::testcall::on;

    #[tokio::test]
    async fn confirm_photo_upload_http() {
        let Some(h) = Harness::with_db() else { return };
        let me = h.visible_member();
        let f = h.upload(FileFeatureType::ProfilePhoto, 800, 600);
        let body = |id: &str, w: i64, ht: i64| json!({"uploadId": id, "width": w, "height": ht});
        let (s, _) = on(&h, "POST", "/v1/photos", None, Some(body(&f, 800, 600))).await;
        assert_eq!(s, 401);
        for bad in [
            body("nope", 800, 600),
            body(&f, 0, 600),
            body(&f, 800, 20001),
            json!({"uploadId": f, "width": 800, "height": 600, "position": 9}),
            json!({"uploadId": f, "width": 800, "height": 600, "position": -1}),
        ] {
            let (s, b) = on(&h, "POST", "/v1/photos", Some(&me), Some(bad.clone())).await;
            assert_eq!(s, 422, "{bad} {b}");
        }
        let (s, b) = on(
            &h,
            "POST",
            "/v1/photos",
            Some(&me),
            Some(body(&f, 100, 600)),
        )
        .await;
        assert_eq!((s, b["code"].as_str()), (400, Some("PHOTO_INVALID")), "{b}");
        let (s, b) = on(
            &h,
            "POST",
            "/v1/photos",
            Some(&me),
            Some(body(&f, 800, 600)),
        )
        .await;
        assert_eq!(s, 200, "{b}");
        assert_eq!(b["photo"]["position"], 0);
        assert_eq!(b["photo"]["width"], 800);
        assert!(b["photo"]["url"].is_string());
    }
}
