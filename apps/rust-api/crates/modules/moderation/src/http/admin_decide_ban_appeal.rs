//! `adminDecideBanAppeal`: `POST /v1/admin/moderation/appeals/{id}/decide` (MOD-85..88).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::schemas::{AppealOutputBody, invalid, meta};
use crate::app::UseCases;

// The path of `adminDecideBanAppeal`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminDecideBanAppealPath {
    #[param(format = Uuid)]
    id: String,
}

// The decision.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum DecisionChoice {
    #[serde(rename = "OVERTURN")]
    Overturn,
    #[serde(rename = "UPHOLD")]
    Uphold,
}

// The body of `adminDecideBanAppeal`.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = DecideBanAppealInputBody)]
#[serde(deny_unknown_fields)]
pub struct AdminDecideBanAppealInputBody {
    #[schema(inline)]
    decision: DecisionChoice,
    /// At least 10 characters, internal
    #[schema(max_length = 2000)]
    note: String,
}

#[utoipa::path(
    post,
    path = "/admin/moderation/appeals/{id}/decide",
    operation_id = "adminDecideBanAppeal",
    tag = "admin-moderation",
    summary = "Uphold or overturn an appeal; overturning restores the member (MOD-85)",
    params(AdminDecideBanAppealPath),
    request_body = AdminDecideBanAppealInputBody,
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = AppealOutputBody))
)]
pub(super) async fn admin_decide_ban_appeal(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminDecideBanAppealPath>,
    Json(body): Json<AdminDecideBanAppealInputBody>,
) -> HttpResult<Json<AppealOutputBody>> {
    cases.require(&admin, PermissionKey::ReportResolve)?;
    let overturn = matches!(body.decision, DecisionChoice::Overturn);
    if overturn {
        cases.require(&admin, PermissionKey::UserRestore)?;
    }
    if !ids::valid(&path.id) {
        return Err(invalid("path.id", "expected string to be RFC 9562 UUID").into());
    }
    if body.note.chars().count() > 2000 {
        return Err(invalid("body.note", "expected length <= 2000").into());
    }
    let item = cases
        .admin_decide_ban_appeal(&admin.admin_id, &path.id, overturn, &body.note, &meta(&ctx))
        .await?;
    Ok(Json(AppealOutputBody {
        appeal: item.into(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::{admin, on, staff};
    use oxb_kernel_core::enums::ModerationActionType as T;

    const NOTE: &str = "a long enough note";

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_decide_ban_appeal_http() {
        let Some(h) = Harness::with_db() else { return };
        let (adm, adm_id) = admin(&h, "admin", "admin@example.test");
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let user = h.user();
        let ban = h.act(&user, T::Ban, None).await;
        let id = h.appeal(&ban).await;
        let path = format!("/v1/admin/moderation/appeals/{id}/decide");
        let body = |d: &str| json!({ "decision": d, "note": NOTE });

        let (st, _) = on(&h, "POST", &path, None, Some(body("UPHOLD"))).await;
        assert_eq!(st, 401);
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&staff("nobody")),
            Some(body("UPHOLD")),
        )
        .await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        // An overturn also needs user:restore; the refusal leaves the appeal open.
        let (st, v) = on(&h, "POST", &path, Some(&moderator), Some(body("OVERTURN"))).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        assert_eq!(h.status_of(&user), "BANNED");
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&adm),
            Some(json!({ "decision": "OVERTURN", "note": "short" })),
        )
        .await;
        assert_eq!((st, code(&v)), (400, Some("NOTE_REQUIRED")));
        let (st, v) = on(&h, "POST", &path, Some(&adm), Some(body("MAYBE"))).await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));

        let (st, v) = on(&h, "POST", &path, Some(&adm), Some(body("OVERTURN"))).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(
            (
                v["appeal"]["status"].as_str(),
                v["appeal"]["decidedBy"].as_str()
            ),
            (Some("OVERTURNED"), Some(adm_id.as_str()))
        );
        assert_eq!(v["appeal"]["note"], NOTE);
        assert_eq!(h.status_of(&user), "ACTIVE");
        let (st, v) = on(&h, "POST", &path, Some(&moderator), Some(body("UPHOLD"))).await;
        assert_eq!((st, code(&v)), (409, Some("ALREADY_RESOLVED")));

        // A moderator upholds on their own.
        let other = h.user();
        let ban = h.act(&other, T::Ban, None).await;
        let id = h.appeal(&ban).await;
        let (st, v) = on(
            &h,
            "POST",
            &format!("/v1/admin/moderation/appeals/{id}/decide"),
            Some(&moderator),
            Some(body("UPHOLD")),
        )
        .await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(v["appeal"]["status"], "UPHELD");
        assert_eq!(h.status_of(&other), "BANNED");

        let (st, v) = on(
            &h,
            "POST",
            "/v1/admin/moderation/appeals/not-a-uuid/decide",
            Some(&adm),
            Some(body("UPHOLD")),
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(
            &h,
            "POST",
            &format!("/v1/admin/moderation/appeals/{}/decide", new_id()),
            Some(&adm),
            Some(body("UPHOLD")),
        )
        .await;
        assert_eq!((st, code(&v)), (404, Some("NOT_FOUND")));
    }
}
