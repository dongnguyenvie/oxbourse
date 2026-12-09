//! `conversation`: `GET /v1/conversations/{conversationId}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{ChatConversation, check_uuid};
use crate::app::UseCases;

// The path of `conversation`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct ConversationPath {
    #[serde(rename = "conversationId")]
    #[param(format = Uuid)]
    conversation_id: String,
}

// The response of `conversation`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ChatConversationOutputBody)]
#[serde(deny_unknown_fields)]
pub struct ChatConversationOutputBody {
    conversation: ChatConversation,
}

#[utoipa::path(
    get,
    path = "/conversations/{conversationId}",
    operation_id = "conversation",
    tag = "chats",
    summary = "One open conversation; NOT_FOUND when closed, foreign or blocked (CHA-29)",
    security(("memberBearer" = [])),
    params(ConversationPath),
    responses((status = 200, description = "OK", body = ChatConversationOutputBody))
)]
pub(super) async fn conversation(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<ConversationPath>,
) -> HttpResult<Json<ChatConversationOutputBody>> {
    check_uuid("path.conversationId", &path.conversation_id)?;
    let c = cases
        .conversation(&member.user_id, &path.conversation_id)
        .await?;
    Ok(Json(ChatConversationOutputBody {
        conversation: c.into(),
    }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use oxb_kernel_core::ids;

    #[tokio::test]
    async fn conversation_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b, cid) = h.pair().await;
        let (st, v) = on(
            &h,
            "GET",
            &format!("/v1/conversations/{cid}"),
            Some(&a),
            None,
        )
        .await;
        assert_eq!(st, 200);
        assert_eq!(v["conversation"]["id"], cid);
        assert_eq!(v["conversation"]["otherUserId"], b);
        let (st, v) = on(&h, "GET", &format!("/v1/conversations/{cid}"), None, None).await;
        assert_eq!(st, 401, "{v}");
        let (st, v) = on(&h, "GET", "/v1/conversations/not-a-uuid", Some(&a), None).await;
        assert_eq!((st, v["code"].as_str()), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(
            &h,
            "GET",
            &format!("/v1/conversations/{}", ids::new_string()),
            Some(&a),
            None,
        )
        .await;
        assert_eq!((st, v["code"].as_str()), (404, Some("NOT_FOUND")));
        let (st, _) = on(
            &h,
            "GET",
            &format!("/v1/conversations/{cid}"),
            Some(&h.user()),
            None,
        )
        .await;
        assert_eq!(st, 404);
    }
}
