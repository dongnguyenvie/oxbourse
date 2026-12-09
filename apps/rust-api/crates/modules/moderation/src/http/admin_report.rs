//! `adminReport`: `GET /v1/admin/moderation/reports/{id}` (MOD-14, MOD-27).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::queue_schemas::ReportOutputBody;
use super::schemas::{invalid, meta};
use crate::app::UseCases;

// The path of `adminReport`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminReportPath {
    #[param(format = Uuid)]
    id: String,
}

#[utoipa::path(
    get,
    path = "/admin/moderation/reports/{id}",
    operation_id = "adminReport",
    tag = "admin-moderation",
    summary = "A report with its evidence; logs evidence.view (MOD-14, MOD-27)",
    params(AdminReportPath),
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = ReportOutputBody))
)]
pub(super) async fn admin_report(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminReportPath>,
) -> HttpResult<Json<ReportOutputBody>> {
    cases.require(&admin, PermissionKey::ReportRead)?;
    if !ids::valid(&path.id) {
        return Err(invalid("path.id", "expected string to be RFC 9562 UUID").into());
    }
    let can_evidence = cases.require(&admin, PermissionKey::EvidenceRead).is_ok();
    let detail = cases
        .admin_report(&admin.admin_id, &path.id, can_evidence, &meta(&ctx))
        .await?;
    Ok(Json(ReportOutputBody {
        report: detail.into(),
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
    async fn admin_report_http() {
        let Some(h) = Harness::with_db() else { return };
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let (reporter, target) = (h.user(), h.user());
        let r = h.report(&reporter, &target, "OPEN", 5);
        h.reports.snapshots.lock().unwrap().insert(
            r.id.clone(),
            vec![crate::domain::SnapshotRow {
                id: new_id(),
                profile_snapshot: Some(
                    json!({ "photos": [{ "photoId": "p1", "key": "photos/p1.jpg" }] }),
                ),
                chat_snapshot: Some(
                    json!({ "messages": [{ "id": "m1", "photo": { "key": "chat/m1.jpg" } }] }),
                ),
                created_at: h.clock.now(),
            }],
        );
        let path = format!("/v1/admin/moderation/reports/{}", r.id);
        let (st, _) = on(&h, "GET", &path, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", &path, Some(&staff("nobody")), None).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        assert_eq!(h.audit_of("evidence.view").len(), 0);
        let (st, v) = on(&h, "GET", &path, Some(&moderator), None).await;
        assert_eq!(st, 200, "{v}");
        let rep = &v["report"];
        assert_eq!(
            (
                rep["id"].as_str(),
                rep["reportedId"].as_str(),
                rep["reporterFirstName"].as_str()
            ),
            (Some(r.id.as_str()), Some(target.as_str()), Some("Ann"))
        );
        let ev = &rep["evidence"][0];
        assert_eq!(
            ev["photos"][0]["url"],
            "memory://test-bucket/photos/p1.jpg?get"
        );
        assert_eq!(
            ev["chatPhotos"][0]["url"],
            "memory://test-bucket/chat/m1.jpg?get"
        );
        assert!(rep["targetReports"].is_array() && rep["targetActions"].is_array());
        assert_eq!(h.audit_of("evidence.view").len(), 1);
        let (st, v) = on(
            &h,
            "GET",
            "/v1/admin/moderation/reports/not-a-uuid",
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(
            &h,
            "GET",
            &format!("/v1/admin/moderation/reports/{}", new_id()),
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!((st, code(&v)), (404, Some("NOT_FOUND")));
    }
}
