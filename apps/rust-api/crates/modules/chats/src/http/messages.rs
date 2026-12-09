//! `messages`: `GET /v1/conversations/{conversationId}/messages`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Path, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{ChatMessage, check_first, check_uuid};
use crate::app::{MessagesInput, UseCases};
use crate::domain::MESSAGES_PAGE_SIZE;

// The path of `messages`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct MessagesPath {
    #[serde(rename = "conversationId")]
    #[param(format = Uuid)]
    conversation_id: String,
}

// The query of `messages`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MessagesQuery {
    /// Page size
    #[serde(default)]
    #[param(minimum = 1, maximum = 100)]
    first: Option<i64>,
    /// Messages older than this message id (history)
    #[serde(default)]
    #[param(format = Uuid)]
    before: Option<String>,
    /// Messages newer than this message id (catch up)
    #[serde(default)]
    #[param(format = Uuid)]
    after: Option<String>,
}

// The response of `messages`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = PageChatMessage)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageChatMessage {
    #[schema(nullable = true)]
    data: Vec<ChatMessage>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/conversations/{conversationId}/messages",
    operation_id = "messages",
    tag = "chats",
    summary = "CHA-23, CHA-15: messages newest first; before for history, after to catch up",
    security(("memberBearer" = [])),
    params(MessagesPath, MessagesQuery),
    responses((status = 200, description = "OK", body = PageChatMessage))
)]
pub(super) async fn messages(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<MessagesPath>,
    Query(q): Query<MessagesQuery>,
) -> HttpResult<Json<PageChatMessage>> {
    check_uuid("path.conversationId", &path.conversation_id)?;
    let first = check_first(q.first, MESSAGES_PAGE_SIZE)?;
    if let Some(b) = q.before.as_deref().filter(|b| !b.is_empty()) {
        check_uuid("query.before", b)?;
    }
    if let Some(a) = q.after.as_deref().filter(|a| !a.is_empty()) {
        check_uuid("query.after", a)?;
    }
    let page = cases
        .messages(
            &member.user_id,
            &path.conversation_id,
            MessagesInput {
                first,
                before: q.before,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageChatMessage {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;

    #[tokio::test]
    async fn messages_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b, cid) = h.pair().await;
        let mut sent = vec![];
        for i in 0..3 {
            sent.push(h.say(&cid, &a, &format!("m{i}")).await.id);
        }
        let url = format!("/v1/conversations/{cid}/messages");
        let (st, _) = on(&h, "GET", &url, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", &format!("{url}?first=2"), Some(&b), None).await;
        assert_eq!(st, 200);
        assert_eq!(v["data"][0]["id"], sent[2]);
        assert_eq!(v["data"][0]["mine"], false);
        assert_eq!(v["pageInfo"]["hasNextPage"], true);
        let (_, v) = on(
            &h,
            "GET",
            &format!("{url}?before={}", sent[1]),
            Some(&b),
            None,
        )
        .await;
        assert_eq!(v["data"][0]["id"], sent[0]);
        let (_, v) = on(
            &h,
            "GET",
            &format!("{url}?after={}", sent[0]),
            Some(&a),
            None,
        )
        .await;
        assert_eq!(v["data"].as_array().unwrap().len(), 2);
        assert_eq!(v["data"][0]["status"], "SENT");
        for bad in ["first=0", "first=101", "before=x", "after=x"] {
            let (st, v) = on(&h, "GET", &format!("{url}?{bad}"), Some(&a), None).await;
            assert_eq!(
                (st, v["code"].as_str()),
                (422, Some("VALIDATION_FAILED")),
                "{bad}"
            );
        }
        let (st, _) = on(&h, "GET", &url, Some(&h.user()), None).await;
        assert_eq!(st, 404);
        let (st, _) = on(&h, "GET", "/v1/conversations/x/messages", Some(&a), None).await;
        assert_eq!(st, 422);
    }
}
