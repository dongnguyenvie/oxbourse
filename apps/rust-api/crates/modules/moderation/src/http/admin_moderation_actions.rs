//! `adminModerationActions`: `GET /v1/admin/moderation/users/{userId}/actions` (MOD-20).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{ActionsOutputBody, invalid};
use crate::app::UseCases;

// The path of `adminModerationActions`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminModerationActionsPath {
    #[serde(rename = "userId")]
    #[param(format = Uuid)]
    user_id: String,
}

#[utoipa::path(
    get,
    path = "/admin/moderation/users/{userId}/actions",
    operation_id = "adminModerationActions",
    tag = "admin-moderation",
    summary = "A member's action history, newest first",
    params(AdminModerationActionsPath),
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = ActionsOutputBody))
)]
pub(super) async fn admin_moderation_actions(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    Path(path): Path<AdminModerationActionsPath>,
) -> HttpResult<Json<ActionsOutputBody>> {
    cases.require(&admin, PermissionKey::UserRead)?;
    if !ids::valid(&path.user_id) {
        return Err(invalid("path.userId", "expected string to be RFC 9562 UUID").into());
    }
    let rows = cases.admin_moderation_actions(&path.user_id).await?;
    Ok(Json(ActionsOutputBody {
        actions: rows.into_iter().map(Into::into).collect(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::{admin, on, staff};
    use oxb_kernel_core::enums::ModerationActionType as T;

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_moderation_actions_http() {
        let Some(h) = Harness::with_db() else { return };
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let user = h.user();
        let warn = h.act(&user, T::Warn, None).await;
        h.clock.advance(chrono::Duration::seconds(5));
        let ban = h.act(&user, T::Ban, None).await;
        let path = format!("/v1/admin/moderation/users/{user}/actions");
        let (st, _) = on(&h, "GET", &path, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", &path, Some(&staff("nobody")), None).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        let (st, v) = on(&h, "GET", &path, Some(&moderator), None).await;
        assert_eq!(st, 200);
        let ids: Vec<_> = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(ids, vec![ban.id, warn.id]);
        let (st, v) = on(
            &h,
            "GET",
            "/v1/admin/moderation/users/not-a-uuid/actions",
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(
            &h,
            "GET",
            &format!("/v1/admin/moderation/users/{}/actions", new_id()),
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!((st, v["actions"].as_array().map(Vec::len)), (200, Some(0)));
    }
}
