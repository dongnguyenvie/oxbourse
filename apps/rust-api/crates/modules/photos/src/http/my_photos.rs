//! `myPhotos`: `GET /v1/photos`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::schemas::PhotosOutput;
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/photos",
    operation_id = "myPhotos",
    tag = "photos",
    summary = "The signed-in member's photos in order (PHO-6)",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = PhotosOutput))
)]
pub(super) async fn my_photos(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
) -> HttpResult<Json<PhotosOutput>> {
    let rows = cases.my_photos(&member.user_id).await?;
    Ok(Json(PhotosOutput::of(rows)))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;

    #[tokio::test]
    async fn my_photos_http() {
        let h = Harness::new();
        let (s, _) = on(&h, "GET", "/v1/photos", None, None).await;
        assert_eq!(s, 401);
        let me = h.visible_member();
        let (s, b) = on(&h, "GET", "/v1/photos", Some(&me), None).await;
        assert_eq!(s, 200);
        assert_eq!(b["data"], serde_json::json!([]));
        let (p0, p1) = (h.photo(&me, 0), h.photo(&me, 1));
        let (s, b) = on(&h, "GET", "/v1/photos", Some(&me), None).await;
        assert_eq!(s, 200);
        let data = b["data"].as_array().unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0]["id"], p0.id);
        assert_eq!(data[1]["id"], p1.id);
        assert_eq!(data[1]["position"], 1);
        for k in ["url", "width", "height", "createdAt"] {
            assert!(data[0].get(k).is_some(), "{k}");
        }
    }
}
