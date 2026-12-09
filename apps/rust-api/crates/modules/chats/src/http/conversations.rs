//! `conversations`: `GET /v1/conversations`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{ChatConversation, check_first};
use crate::app::UseCases;
use crate::domain::CONVERSATIONS_PAGE_SIZE;

// The query of `conversations`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConversationsQuery {
    /// Page size
    #[serde(default)]
    #[param(minimum = 1, maximum = 100)]
    first: Option<i64>,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
}

// The response of `conversations`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = PageChatConversation)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageChatConversation {
    #[schema(nullable = true)]
    data: Vec<ChatConversation>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/conversations",
    operation_id = "conversations",
    tag = "chats",
    summary = "CHA-21..23: open conversations with a message, latest first",
    security(("memberBearer" = [])),
    params(ConversationsQuery),
    responses((status = 200, description = "OK", body = PageChatConversation))
)]
pub(super) async fn conversations(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Query(q): Query<ConversationsQuery>,
) -> HttpResult<Json<PageChatConversation>> {
    let first = check_first(q.first, CONVERSATIONS_PAGE_SIZE)?;
    let page = cases
        .conversations(
            &member.user_id,
            PageInput {
                first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageChatConversation {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;

    #[tokio::test]
    async fn conversations_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, _b, cid) = h.pair().await;
        let (st, _) = on(&h, "GET", "/v1/conversations", None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", "/v1/conversations", Some(&a), None).await;
        assert_eq!(st, 200);
        assert_eq!(v["data"].as_array().unwrap().len(), 0, "no message yet");
        assert_eq!(v["pageInfo"]["hasNextPage"], false);
        let (other, third) = (h.user(), h.user());
        let c2 = h.conversation_of(&a, &other).await;
        let c3 = h.conversation_of(&a, &third).await;
        h.say(&cid, &a, "one").await;
        h.clock.advance(std::time::Duration::from_secs(1));
        h.say(&c2, &other, "two").await;
        h.clock.advance(std::time::Duration::from_secs(1));
        h.say(&c3, &third, "three").await;
        let (st, v) = on(&h, "GET", "/v1/conversations?first=2", Some(&a), None).await;
        assert_eq!(st, 200);
        assert_eq!(v["data"][0]["id"], c3);
        assert_eq!(v["data"][1]["id"], c2);
        assert_eq!(v["data"][0]["unreadCount"], 1);
        assert_eq!(v["pageInfo"]["hasNextPage"], true);
        let after = v["pageInfo"]["endCursor"].as_str().unwrap().to_owned();
        let (_, v) = on(
            &h,
            "GET",
            &format!("/v1/conversations?first=2&after={after}"),
            Some(&a),
            None,
        )
        .await;
        assert_eq!(v["data"][0]["id"], cid);
        for bad in ["first=0", "first=101", "first=x"] {
            let (st, v) = on(
                &h,
                "GET",
                &format!("/v1/conversations?{bad}"),
                Some(&a),
                None,
            )
            .await;
            assert_eq!(
                (st, v["code"].as_str()),
                (422, Some("VALIDATION_FAILED")),
                "{bad}"
            );
        }
        let (st, v) = on(&h, "GET", "/v1/conversations?after=garbage", Some(&a), None).await;
        assert_eq!((st, v["code"].as_str()), (404, Some("NOT_FOUND")));
    }
}
