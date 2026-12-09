//! `myModerationNotices`: `GET /v1/moderation/notices` (MOD-33).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::UseCases;

// The only kind of notice.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum NoticeType {
    #[serde(rename = "WARN")]
    Warn,
}

// A warning the member has not acknowledged.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Notice)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoticeBody {
    id: String,
    #[schema(inline)]
    r#type: NoticeType,
    created_at: DateTime<Utc>,
}

// The response of `myModerationNotices`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = NoticesOutput)]
#[serde(deny_unknown_fields)]
pub struct NoticesOutputBody {
    #[schema(nullable = true)]
    notices: Vec<NoticeBody>,
}

#[utoipa::path(
    get,
    path = "/moderation/notices",
    operation_id = "myModerationNotices",
    tag = "moderation",
    summary = "Warning notices not yet acknowledged, oldest first (MOD-33)",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = NoticesOutputBody))
)]
pub(super) async fn my_moderation_notices(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
) -> HttpResult<Json<NoticesOutputBody>> {
    let rows = cases.my_moderation_notices(&m.user_id).await?;
    Ok(Json(NoticesOutputBody {
        notices: rows
            .into_iter()
            .map(|a| NoticeBody {
                id: a.id,
                r#type: NoticeType::Warn,
                created_at: a.created_at,
            })
            .collect(),
    }))
}

#[cfg(test)]
mod tests {

    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use oxb_kernel_core::enums::ModerationActionType as T;

    #[tokio::test]
    async fn my_moderation_notices_http() {
        let Some(h) = Harness::with_db() else { return };
        let (me, other) = (h.user(), h.user());
        let warn = h.act(&me, T::Warn, None).await;
        let (st, _) = on(&h, "GET", "/v1/moderation/notices", None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", "/v1/moderation/notices", Some(&me), None).await;
        assert_eq!(st, 200);
        assert_eq!(v["notices"].as_array().unwrap().len(), 1);
        assert_eq!(v["notices"][0]["id"], warn.id);
        assert_eq!(v["notices"][0]["type"], "WARN");
        assert!(v["notices"][0]["createdAt"].is_string());
        let (st, v) = on(&h, "GET", "/v1/moderation/notices", Some(&other), None).await;
        assert_eq!((st, v["notices"].as_array().map(Vec::len)), (200, Some(0)));
    }
}
