//! `adminDismissFlag`: `POST /v1/admin/moderation/flags/{id}/dismiss` (MOD-39).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::ids;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::queue_schemas::FlagOutputBody;
use super::schemas::{invalid, meta};
use crate::app::UseCases;

// The path of `adminDismissFlag`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminDismissFlagPath {
    #[param(format = Uuid)]
    id: String,
}

#[utoipa::path(
    post,
    path = "/admin/moderation/flags/{id}/dismiss",
    operation_id = "adminDismissFlag",
    tag = "admin-moderation",
    summary = "Closes one open flag; dismissing AUTO_HIDDEN lifts the hide (MOD-39)",
    params(AdminDismissFlagPath),
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = FlagOutputBody))
)]
pub(super) async fn admin_dismiss_flag(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminDismissFlagPath>,
) -> HttpResult<Json<FlagOutputBody>> {
    cases.require(&admin, PermissionKey::FlagReview)?;
    if !ids::valid(&path.id) {
        return Err(invalid("path.id", "expected string to be RFC 9562 UUID").into());
    }
    let flag = cases
        .admin_dismiss_flag(&admin.admin_id, &path.id, &meta(&ctx))
        .await?;
    Ok(Json(FlagOutputBody { flag: flag.into() }))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::{admin, on, staff};

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_dismiss_flag_http() {
        let Some(h) = Harness::with_db() else { return };
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let hidden = h.member("HIDDEN");
        let f = h.flag(&hidden, "AUTO_HIDDEN", "NORMAL", 5);
        let path = format!("/v1/admin/moderation/flags/{}/dismiss", f.id);
        let (st, _) = on(&h, "POST", &path, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "POST", &path, Some(&staff("nobody")), None).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        let (st, v) = on(&h, "POST", &path, Some(&moderator), None).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(
            (v["flag"]["id"].as_str(), v["flag"]["resolution"].as_str()),
            (Some(f.id.as_str()), Some("DISMISS"))
        );
        assert!(v["flag"]["resolvedAt"].is_string());
        assert_eq!(h.status_of(&hidden), "ACTIVE");
        let (st, v) = on(&h, "POST", &path, Some(&moderator), None).await;
        assert_eq!((st, code(&v)), (409, Some("ALREADY_RESOLVED")));
        let (st, v) = on(
            &h,
            "POST",
            "/v1/admin/moderation/flags/not-a-uuid/dismiss",
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(
            &h,
            "POST",
            &format!("/v1/admin/moderation/flags/{}/dismiss", new_id()),
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!((st, code(&v)), (404, Some("NOT_FOUND")));
    }
}
