//! `memberPhotos`: `GET /v1/members/{memberId}/photos`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{PhotosOutput, check_uuid};
use crate::app::UseCases;

// The path of `memberPhotos`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct MemberPhotosPath {
    #[serde(rename = "memberId")]
    #[param(format = Uuid)]
    member_id: String,
}

#[utoipa::path(
    get,
    path = "/members/{memberId}/photos",
    operation_id = "memberPhotos",
    tag = "photos",
    summary = "Another member's gallery in order; NOT_FOUND when hidden or blocked (PHO-9)",
    security(("memberBearer" = [])),
    params(MemberPhotosPath),
    responses((status = 200, description = "OK", body = PhotosOutput))
)]
pub(super) async fn member_photos(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<MemberPhotosPath>,
) -> HttpResult<Json<PhotosOutput>> {
    check_uuid("path.memberId", &path.member_id)?;
    let rows = cases
        .member_photos(&member.user_id, &path.member_id)
        .await?;
    Ok(Json(PhotosOutput::of(rows)))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::on;

    #[tokio::test]
    async fn member_photos_http() {
        let h = Harness::new();
        let path = |id: &str| format!("/v1/members/{id}/photos");
        let viewer = h.visible_member();
        let member = h.visible_member();
        let p = h.photo(&member, 0);
        let (s, _) = on(&h, "GET", &path(&member), None, None).await;
        assert_eq!(s, 401);
        let (s, b) = on(&h, "GET", &path("nope"), Some(&viewer), None).await;
        assert_eq!(s, 422, "{b}");
        let (s, b) = on(&h, "GET", &path(&new_id()), Some(&viewer), None).await;
        assert_eq!((s, b["code"].as_str()), (404, Some("NOT_FOUND")));
        let (s, b) = on(&h, "GET", &path(&member), Some(&viewer), None).await;
        assert_eq!(s, 200);
        assert_eq!(b["data"][0]["id"], p.id);
        h.blocks
            .0
            .lock()
            .unwrap()
            .insert((viewer.clone(), member.clone()));
        let (s, b) = on(&h, "GET", &path(&member), Some(&viewer), None).await;
        assert_eq!((s, b["code"].as_str()), (404, Some("NOT_FOUND")));
    }
}
