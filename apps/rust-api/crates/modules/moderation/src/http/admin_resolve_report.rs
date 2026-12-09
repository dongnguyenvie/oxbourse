//! `adminResolveReport`: `POST /v1/admin/moderation/reports/{id}/resolve` (MOD-15, MOD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::{ModerationActionType, PermissionKey, ReportDecision};
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::queue_schemas::{
    DismissReasonChoice, ReportDecisionChoice, ReportItemOutputBody, SanctionInputBody,
};
use super::schemas::{invalid, meta};
use crate::app::{ResolveReportInput, SanctionInput, UseCases};

// The path of `adminResolveReport`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminResolveReportPath {
    #[param(format = Uuid)]
    id: String,
}

// The body of `adminResolveReport`.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = ResolveReportInputBody)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminResolveReportInputBody {
    #[schema(inline)]
    decision: ReportDecisionChoice,
    #[serde(default)]
    #[schema(inline, nullable = false)]
    dismiss_reason: Option<DismissReasonChoice>,
    /// At least 10 characters, internal (MOD-16)
    #[schema(max_length = 2000)]
    note: String,
    #[serde(default)]
    #[schema(nullable = false)]
    action: Option<SanctionInputBody>,
}

fn sanction_permission(kind: ModerationActionType) -> PermissionKey {
    match kind {
        ModerationActionType::Warn => PermissionKey::UserWarn,
        ModerationActionType::Suspend => PermissionKey::UserSuspend,
        ModerationActionType::Ban => PermissionKey::UserBan,
        ModerationActionType::Restore => PermissionKey::UserRestore,
    }
}

#[utoipa::path(
    post,
    path = "/admin/moderation/reports/{id}/resolve",
    operation_id = "adminResolveReport",
    tag = "admin-moderation",
    summary = "Dismisses a report, or takes a sanction and closes every open report on the target (MOD-15, MOD-31)",
    params(AdminResolveReportPath),
    request_body = AdminResolveReportInputBody,
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = ReportItemOutputBody))
)]
pub(super) async fn admin_resolve_report(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminResolveReportPath>,
    Json(body): Json<AdminResolveReportInputBody>,
) -> HttpResult<Json<ReportItemOutputBody>> {
    cases.require(&admin, PermissionKey::ReportResolve)?;
    if !ids::valid(&path.id) {
        return Err(invalid("path.id", "expected string to be RFC 9562 UUID").into());
    }
    if body.note.chars().count() > 2000 {
        return Err(invalid("body.note", "expected length <= 2000").into());
    }
    let decision: ReportDecision = body.decision.into();
    let mut action = None;
    if decision == ReportDecision::Action
        && let Some(a) = body.action
    {
        if a.reason.chars().count() > 64 {
            return Err(invalid("body.action.reason", "expected length <= 64").into());
        }
        cases.require(&admin, sanction_permission(a.kind()))?;
        action = Some(SanctionInput {
            kind: a.kind(),
            reason: a.reason,
            days: a.days,
        });
    }
    let item = cases
        .admin_resolve_report(
            &admin.admin_id,
            ResolveReportInput {
                report_id: path.id,
                decision,
                dismiss_reason: body.dismiss_reason.map(|r| r.as_str().to_owned()),
                note: body.note,
                action,
            },
            &meta(&ctx),
        )
        .await?;
    Ok(Json(ReportItemOutputBody {
        report: item.into(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::{admin, on, staff};

    const NOTE: &str = "a long enough note";

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_resolve_report_http() {
        let Some(h) = Harness::with_db() else { return };
        let (adm, adm_id) = admin(&h, "admin", "admin@example.test");
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let reporter = h.user();
        let target = h.user();
        let r = h.report(&reporter, &target, "OPEN", 5);
        let path = format!("/v1/admin/moderation/reports/{}/resolve", r.id);
        let dismiss =
            json!({ "decision": "DISMISS", "dismissReason": "NOT_A_VIOLATION", "note": NOTE });
        let ban = json!({ "decision": "ACTION", "note": NOTE, "action": { "type": "BAN", "reason": "SPAM" } });

        let (st, _) = on(&h, "POST", &path, None, Some(dismiss.clone())).await;
        assert_eq!(st, 401);
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&staff("nobody")),
            Some(dismiss.clone()),
        )
        .await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        // The sanction's own permission: a moderator cannot ban.
        let (st, v) = on(&h, "POST", &path, Some(&moderator), Some(ban.clone())).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&moderator),
            Some(json!({ "decision": "ACTION", "note": NOTE })),
        )
        .await;
        assert_eq!((st, code(&v)), (400, Some("ACTION_REQUIRED")));
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&moderator),
            Some(json!({ "decision": "DISMISS", "note": "short" })),
        )
        .await;
        assert_eq!((st, code(&v)), (400, Some("NOTE_REQUIRED")));
        for bad in [
            json!({ "decision": "MAYBE", "note": NOTE }),
            json!({ "decision": "DISMISS", "dismissReason": "BOGUS", "note": NOTE }),
            json!({ "decision": "ACTION", "note": NOTE, "action": { "type": "BAN", "reason": "x".repeat(65) } }),
        ] {
            let (st, v) = on(&h, "POST", &path, Some(&adm), Some(bad)).await;
            assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        }

        let (st, v) = on(&h, "POST", &path, Some(&adm), Some(ban)).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(
            (
                v["report"]["status"].as_str(),
                v["report"]["resolution"].as_str()
            ),
            (Some("ACTIONED"), Some("BAN"))
        );
        assert_eq!(v["report"]["resolvedBy"], adm_id);
        assert_eq!(h.status_of(&target), "BANNED");
        let (st, v) = on(&h, "POST", &path, Some(&adm), Some(dismiss.clone())).await;
        assert_eq!((st, code(&v)), (409, Some("ALREADY_RESOLVED")));

        let other = h.report(&reporter, &h.user(), "OPEN", 4);
        let (st, v) = on(
            &h,
            "POST",
            &format!("/v1/admin/moderation/reports/{}/resolve", other.id),
            Some(&moderator),
            Some(dismiss.clone()),
        )
        .await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(
            (
                v["report"]["status"].as_str(),
                v["report"]["resolution"].as_str()
            ),
            (Some("DISMISSED"), Some("NOT_A_VIOLATION"))
        );
        let (st, v) = on(
            &h,
            "POST",
            "/v1/admin/moderation/reports/not-a-uuid/resolve",
            Some(&adm),
            Some(dismiss.clone()),
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(
            &h,
            "POST",
            &format!("/v1/admin/moderation/reports/{}/resolve", new_id()),
            Some(&adm),
            Some(dismiss),
        )
        .await;
        assert_eq!((st, code(&v)), (404, Some("NOT_FOUND")));
    }
}
