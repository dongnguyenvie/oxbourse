//! `unreadSummary`: `GET /v1/conversations/unread-summary`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::UseCases;

// The tab badges (CHA-20).
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChatUnreadSummary {
    /// Open conversations with at least one unread message
    #[schema(format = Int64)]
    conversations: i64,
    /// Unread messages across open conversations (the client shows 99+)
    #[schema(format = Int64)]
    messages: i64,
}

#[utoipa::path(
    get,
    path = "/conversations/unread-summary",
    operation_id = "unreadSummary",
    tag = "chats",
    summary = "CHA-20: tab badges",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = ChatUnreadSummary))
)]
pub(super) async fn unread_summary(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
) -> HttpResult<Json<ChatUnreadSummary>> {
    let sum = cases.unread_summary(&member.user_id).await?;
    Ok(Json(ChatUnreadSummary {
        conversations: sum.conversations,
        messages: sum.messages,
    }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use serde_json::json;

    #[tokio::test]
    async fn unread_summary_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b, cid) = h.pair().await;
        let (st, _) = on(&h, "GET", "/v1/conversations/unread-summary", None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(
            &h,
            "GET",
            "/v1/conversations/unread-summary",
            Some(&b),
            None,
        )
        .await;
        assert_eq!((st, &v), (200, &json!({"conversations": 0, "messages": 0})));
        h.say(&cid, &a, "1").await;
        h.say(&cid, &a, "2").await;
        let (_, v) = on(
            &h,
            "GET",
            "/v1/conversations/unread-summary",
            Some(&b),
            None,
        )
        .await;
        assert_eq!(v, json!({"conversations": 1, "messages": 2}));
        h.block(&a);
        let (_, v) = on(
            &h,
            "GET",
            "/v1/conversations/unread-summary",
            Some(&b),
            None,
        )
        .await;
        assert_eq!(v, json!({"conversations": 0, "messages": 0}));
    }
}
