//! `adminModerateUser`: `POST /v1/admin/moderation/users/{userId}/actions` (MOD-16..22, MOD-34).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::{ModerationActionType, PermissionKey};
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::schemas::{ActionOutputBody, ActionTypeChoice, invalid, meta};
use crate::app::{ModerateUserInput, UseCases};

// The path of `adminModerateUser`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminModerateUserPath {
    #[serde(rename = "userId")]
    #[param(format = Uuid)]
    user_id: String,
}

// The body of `adminModerateUser`.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = ModerateUserInputBody)]
#[serde(deny_unknown_fields)]
pub struct AdminModerateUserInputBody {
    #[schema(inline)]
    r#type: ActionTypeChoice,
    /// Reason key (MOD-16)
    #[schema(max_length = 64)]
    reason: String,
    /// At least 10 characters, internal (MOD-16)
    #[schema(max_length = 2000)]
    note: String,
    /// Suspension length, 1 to 90 days
    #[serde(default)]
    #[schema(format = Int64, nullable = false)]
    days: Option<i64>,
}

#[utoipa::path(
    post,
    path = "/admin/moderation/users/{userId}/actions",
    operation_id = "adminModerateUser",
    tag = "admin-moderation",
    summary = "Warn, suspend, ban, or restore; the permission depends on the type (MOD-34)",
    params(AdminModerateUserPath),
    request_body = AdminModerateUserInputBody,
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = ActionOutputBody))
)]
pub(super) async fn admin_moderate_user(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminModerateUserPath>,
    Json(body): Json<AdminModerateUserInputBody>,
) -> HttpResult<Json<ActionOutputBody>> {
    let kind: ModerationActionType = body.r#type.into();
    cases.require(
        &admin,
        match kind {
            ModerationActionType::Warn => PermissionKey::UserWarn,
            ModerationActionType::Suspend => PermissionKey::UserSuspend,
            ModerationActionType::Ban => PermissionKey::UserBan,
            ModerationActionType::Restore => PermissionKey::UserRestore,
        },
    )?;
    if !ids::valid(&path.user_id) {
        return Err(invalid("path.userId", "expected string to be RFC 9562 UUID").into());
    }
    if body.reason.chars().count() > 64 {
        return Err(invalid("body.reason", "expected length <= 64").into());
    }
    if body.note.chars().count() > 2000 {
        return Err(invalid("body.note", "expected length <= 2000").into());
    }
    let action = cases
        .admin_moderate_user(
            &admin.admin_id,
            &path.user_id,
            ModerateUserInput {
                kind,
                reason: body.reason,
                note: body.note,
                days: body.days,
            },
            &meta(&ctx),
        )
        .await?;
    Ok(Json(ActionOutputBody {
        action: action.into(),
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
    async fn admin_moderate_user_http() {
        let Some(h) = Harness::with_db() else { return };
        let (adm, adm_id) = admin(&h, "admin", "admin@example.test");
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let user = h.user();
        let path = format!("/v1/admin/moderation/users/{user}/actions");
        let body = |kind: &str| json!({ "type": kind, "reason": "SPAM", "note": NOTE, "days": 3 });

        let (st, _) = on(&h, "POST", &path, None, Some(body("WARN"))).await;
        assert_eq!(st, 401);
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&staff("nobody")),
            Some(body("WARN")),
        )
        .await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        // The permission follows the type: a moderator warns and suspends, never bans or restores.
        for kind in ["BAN", "RESTORE"] {
            let (st, v) = on(&h, "POST", &path, Some(&moderator), Some(body(kind))).await;
            assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")), "{kind}");
        }
        assert_eq!(h.status_of(&user), "ACTIVE");
        let (st, v) = on(&h, "POST", &path, Some(&moderator), Some(body("SUSPEND"))).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(
            (v["action"]["type"].as_str(), v["action"]["userId"].as_str()),
            (Some("SUSPEND"), Some(user.as_str()))
        );
        assert_eq!(v["action"]["reason"], "SPAM");
        assert!(v["action"]["expiresAt"].is_string());
        assert_eq!(h.status_of(&user), "SUSPENDED");
        let (st, v) = on(&h, "POST", &path, Some(&adm), Some(body("BAN"))).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(v["action"]["actorId"], adm_id);
        assert_eq!(h.status_of(&user), "BANNED");

        // Problems.
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&adm),
            Some(json!({ "type": "WARN", "reason": "SPAM", "note": "short" })),
        )
        .await;
        assert_eq!((st, code(&v)), (400, Some("NOTE_REQUIRED")));
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&adm),
            Some(json!({ "type": "SUSPEND", "reason": "SPAM", "note": NOTE })),
        )
        .await;
        assert_eq!((st, code(&v)), (400, Some("INVALID_DURATION")));
        let (st, v) = on(
            &h,
            "POST",
            &path,
            Some(&adm),
            Some(json!({ "type": "KICK", "reason": "SPAM", "note": NOTE })),
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(
            &h,
            "POST",
            "/v1/admin/moderation/users/not-a-uuid/actions",
            Some(&adm),
            Some(body("WARN")),
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let unknown = format!("/v1/admin/moderation/users/{}/actions", new_id());
        let (st, v) = on(&h, "POST", &unknown, Some(&adm), Some(body("WARN"))).await;
        assert_eq!((st, code(&v)), (404, Some("NOT_FOUND")));
    }
}
