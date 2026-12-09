//! `adminClaimQueueItem`: `POST /v1/admin/moderation/claims` (MOD-12).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json};

use super::queue_schemas::{ClaimInputBody, ClaimOutputBody};
use super::schemas::invalid;
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/admin/moderation/claims",
    operation_id = "adminClaimQueueItem",
    tag = "admin-moderation",
    summary = "Takes or refreshes a 30-minute claim on a queue item (MOD-12)",
    request_body = ClaimInputBody,
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = ClaimOutputBody))
)]
pub(super) async fn admin_claim_queue_item(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    Json(body): Json<ClaimInputBody>,
) -> HttpResult<Json<ClaimOutputBody>> {
    cases.require(&admin, PermissionKey::ReportResolve)?;
    if !ids::valid(&body.id) {
        return Err(invalid("body.id", "expected string to be RFC 9562 UUID").into());
    }
    let claim = cases
        .admin_claim_queue_item(&admin.admin_id, body.r#type.as_str(), &body.id)
        .await?;
    Ok(Json(ClaimOutputBody {
        claim: claim.into(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::{admin, on, staff};

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_claim_queue_item_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, a_id) = admin(&h, "moderator", "a@example.test");
        let (b, _) = admin(&h, "moderator", "b@example.test");
        let r = h.report(&h.user(), &h.user(), "OPEN", 5);
        let path = "/v1/admin/moderation/claims";
        let body = |id: &str| json!({ "type": "REPORT", "id": id });
        let (st, _) = on(&h, "POST", path, None, Some(body(&r.id))).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "POST", path, Some(&staff("nobody")), Some(body(&r.id))).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        let (st, v) = on(&h, "POST", path, Some(&a), Some(body(&r.id))).await;
        assert_eq!(st, 200, "{v}");
        let c = &v["claim"];
        assert_eq!(
            (
                c["itemType"].as_str(),
                c["itemId"].as_str(),
                c["moderatorId"].as_str()
            ),
            (Some("REPORT"), Some(r.id.as_str()), Some(a_id.as_str()))
        );
        assert_eq!(c["moderatorName"], "a@example.test");
        assert!(c["claimedAt"].is_string() && c["expiresAt"].is_string());
        // The holder refreshes; another moderator is told who has it.
        let (st, _) = on(&h, "POST", path, Some(&a), Some(body(&r.id))).await;
        assert_eq!(st, 200);
        let (st, v) = on(&h, "POST", path, Some(&b), Some(body(&r.id))).await;
        assert_eq!((st, code(&v)), (409, Some("CLAIMED")));
        let (st, v) = on(&h, "POST", path, Some(&a), Some(body(&new_id()))).await;
        assert_eq!((st, code(&v)), (404, Some("NOT_FOUND")));
        let (st, v) = on(&h, "POST", path, Some(&a), Some(body("not-a-uuid"))).await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(
            &h,
            "POST",
            path,
            Some(&a),
            Some(json!({ "type": "FLAG", "id": r.id })),
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let closed = h.report(&h.user(), &h.user(), "DISMISSED", 5);
        let (st, v) = on(&h, "POST", path, Some(&a), Some(body(&closed.id))).await;
        assert_eq!((st, code(&v)), (409, Some("ALREADY_RESOLVED")));
    }
}
