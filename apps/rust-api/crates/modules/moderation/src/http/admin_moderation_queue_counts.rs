//! `adminModerationQueueCounts`: `GET /v1/admin/moderation/counts` (MOD-92).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json};

use super::queue_schemas::CountsOutputBody;
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/admin/moderation/counts",
    operation_id = "adminModerationQueueCounts",
    tag = "admin-moderation",
    summary = "Queue counts for the admin home (MOD-92); any admin",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = CountsOutputBody))
)]
pub(super) async fn admin_moderation_queue_counts(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
) -> HttpResult<Json<CountsOutputBody>> {
    let counts = cases.admin_moderation_queue_counts(&admin.admin_id).await?;
    Ok(Json(CountsOutputBody {
        counts: counts.into(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::app::testing::Harness;
    use crate::http::testcall::{admin, on};

    #[tokio::test]
    async fn admin_moderation_queue_counts_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, _) = admin(&h, "moderator", "a@example.test");
        let (target, reporter) = (h.user(), h.user());
        let r = h.report(&reporter, &target, "OPEN", 5);
        h.report(&reporter, &target, "IN_REVIEW", 4);
        let path = "/v1/admin/moderation/counts";
        let (st, _) = on(&h, "GET", path, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", path, Some(&a), None).await;
        assert_eq!(st, 200, "{v}");
        let c = &v["counts"];
        let n = |s: &str| {
            c["reportsByStatus"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["status"] == s)
                .map(|x| x["count"].as_i64().unwrap())
        };
        assert_eq!(
            (n("OPEN"), n("IN_REVIEW"), n("DISMISSED")),
            (Some(1), Some(1), Some(0))
        );
        assert_eq!(c["myClaims"], 0);
        assert!(
            c["autoHidden"].is_i64() && c["openFlags"].is_i64() && c["pendingAppeals"].is_i64()
        );
        on(
            &h,
            "POST",
            "/v1/admin/moderation/claims",
            Some(&a),
            Some(json!({ "type": "REPORT", "id": r.id })),
        )
        .await;
        let (_, v) = on(&h, "GET", path, Some(&a), None).await;
        assert_eq!(v["counts"]["myClaims"], 1);
    }
}
