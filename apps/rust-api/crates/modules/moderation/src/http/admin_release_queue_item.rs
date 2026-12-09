//! `adminReleaseQueueItem`: `POST /v1/admin/moderation/claims/release` (MOD-12).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json};

use super::queue_schemas::ClaimInputBody;
use super::schemas::{ModerationOkOutputBody, invalid};
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/admin/moderation/claims/release",
    operation_id = "adminReleaseQueueItem",
    tag = "admin-moderation",
    summary = "Drops the caller's own claim",
    request_body = ClaimInputBody,
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = ModerationOkOutputBody))
)]
pub(super) async fn admin_release_queue_item(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    Json(body): Json<ClaimInputBody>,
) -> HttpResult<Json<ModerationOkOutputBody>> {
    if !ids::valid(&body.id) {
        return Err(invalid("body.id", "expected string to be RFC 9562 UUID").into());
    }
    cases
        .admin_release_queue_item(&admin.admin_id, body.r#type.as_str(), &body.id)
        .await?;
    Ok(Json(ModerationOkOutputBody::new()))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::Harness;
    use crate::http::testcall::{admin, on};

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_release_queue_item_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, _) = admin(&h, "moderator", "a@example.test");
        let (b, _) = admin(&h, "moderator", "b@example.test");
        let r = h.report(&h.user(), &h.user(), "OPEN", 5);
        let body = json!({ "type": "REPORT", "id": r.id });
        let (st, _) = on(
            &h,
            "POST",
            "/v1/admin/moderation/claims",
            Some(&a),
            Some(body.clone()),
        )
        .await;
        assert_eq!(st, 200);
        assert_eq!(h.claim_rows(&r.id).await, 1);
        let release = "/v1/admin/moderation/claims/release";
        let (st, _) = on(&h, "POST", release, None, Some(body.clone())).await;
        assert_eq!(st, 401);
        // Only the holder drops a claim.
        let (st, _) = on(&h, "POST", release, Some(&b), Some(body.clone())).await;
        assert_eq!(st, 200);
        assert_eq!(h.claim_rows(&r.id).await, 1);
        let (st, v) = on(&h, "POST", release, Some(&a), Some(body.clone())).await;
        assert_eq!((st, v), (200, json!({ "ok": true })));
        assert_eq!(h.claim_rows(&r.id).await, 0);
        // Releasing again is fine; b can now claim.
        let (st, _) = on(&h, "POST", release, Some(&a), Some(body.clone())).await;
        assert_eq!(st, 200);
        let (st, _) = on(
            &h,
            "POST",
            "/v1/admin/moderation/claims",
            Some(&b),
            Some(body),
        )
        .await;
        assert_eq!(st, 200);
        let (st, v) = on(
            &h,
            "POST",
            release,
            Some(&a),
            Some(json!({ "type": "REPORT", "id": "nope" })),
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
    }
}
