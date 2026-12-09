//! `acknowledgeModerationNotice`: `POST /v1/moderation/notices/{id}/acknowledge` (MOD-37).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::ids;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{ModerationOkOutputBody, invalid};
use crate::app::UseCases;

// The path of `acknowledgeModerationNotice`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AcknowledgeModerationNoticePath {
    #[param(format = Uuid)]
    id: String,
}

#[utoipa::path(
    post,
    path = "/moderation/notices/{id}/acknowledge",
    operation_id = "acknowledgeModerationNotice",
    tag = "moderation",
    summary = "The member's OK on a notice (MOD-37)",
    params(AcknowledgeModerationNoticePath),
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = ModerationOkOutputBody))
)]
pub(super) async fn acknowledge_moderation_notice(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    Path(path): Path<AcknowledgeModerationNoticePath>,
) -> HttpResult<Json<ModerationOkOutputBody>> {
    if !ids::valid(&path.id) {
        return Err(invalid("path.id", "expected string to be RFC 9562 UUID").into());
    }
    cases
        .acknowledge_moderation_notice(&m.user_id, &path.id)
        .await?;
    Ok(Json(ModerationOkOutputBody::new()))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use oxb_kernel_core::enums::ModerationActionType as T;

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn acknowledge_moderation_notice_http() {
        let Some(h) = Harness::with_db() else { return };
        let me = h.user();
        let warn = h.act(&me, T::Warn, None).await;
        let path = format!("/v1/moderation/notices/{}/acknowledge", warn.id);
        let (st, _) = on(&h, "POST", &path, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "POST", &path, Some(&me), None).await;
        assert_eq!((st, v), (200, json!({ "ok": true })));
        let (_, v) = on(&h, "GET", "/v1/moderation/notices", Some(&me), None).await;
        assert_eq!(v["notices"].as_array().unwrap().len(), 0);
        let (st, v) = on(
            &h,
            "POST",
            "/v1/moderation/notices/not-a-uuid/acknowledge",
            Some(&me),
            None,
        )
        .await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
    }
}
