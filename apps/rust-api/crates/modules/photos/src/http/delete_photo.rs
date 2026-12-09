//! `deletePhoto`: `DELETE /v1/photos/{id}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::check_uuid;
use crate::app::UseCases;

// The path of `deletePhoto`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct DeletePhotoPath {
    #[param(format = Uuid)]
    id: String,
}

// The response of `deletePhoto`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DeletePhotoOutput {
    ok: bool,
}

#[utoipa::path(
    delete,
    path = "/photos/{id}",
    operation_id = "deletePhoto",
    tag = "photos",
    summary = "Deletes one of the member's photos (PHO-7)",
    security(("memberBearer" = [])),
    params(DeletePhotoPath),
    responses((status = 200, description = "OK", body = DeletePhotoOutput))
)]
pub(super) async fn delete_photo(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<DeletePhotoPath>,
) -> HttpResult<Json<DeletePhotoOutput>> {
    check_uuid("path.id", &path.id)?;
    let out = cases.delete_photo(&member.user_id, &path.id).await?;
    Ok(Json(DeletePhotoOutput { ok: out.ok }))
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::FileFeatureType;
    use serde_json::json;

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::on;

    /// Needs Postgres: the delete compacts the positions in a transaction.
    #[tokio::test]
    async fn delete_photo_http() {
        let Some(h) = Harness::pg() else { return };
        let me = new_id();
        let f = h.upload(FileFeatureType::ProfilePhoto, 640, 480);
        let (s, b) = on(
            &h,
            "POST",
            "/v1/photos",
            Some(&me),
            Some(json!({"uploadId": f, "width": 640, "height": 480})),
        )
        .await;
        assert_eq!(s, 200, "{b}");
        let id = b["photo"]["id"].as_str().unwrap().to_owned();
        let path = |id: &str| format!("/v1/photos/{id}");
        let (s, _) = on(&h, "DELETE", &path(&id), None, None).await;
        assert_eq!(s, 401);
        let (s, r) = on(&h, "DELETE", &path("nope"), Some(&me), None).await;
        assert_eq!(s, 422, "{r}");
        let (s, r) = on(&h, "DELETE", &path(&id), Some(&new_id()), None).await;
        assert_eq!((s, r["code"].as_str()), (404, Some("NOT_FOUND")));
        let (s, r) = on(&h, "DELETE", &path(&id), Some(&me), None).await;
        assert_eq!((s, r["ok"].as_bool()), (200, Some(true)));
        let (s, r) = on(&h, "DELETE", &path(&id), Some(&me), None).await;
        assert_eq!((s, r["code"].as_str()), (404, Some("NOT_FOUND")));
    }
}
