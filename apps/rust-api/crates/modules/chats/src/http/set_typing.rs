//! `setTyping`: `POST /v1/conversations/{conversationId}/typing`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::check_uuid;
use crate::app::UseCases;

// The path of `setTyping`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct SetTypingPath {
    #[serde(rename = "conversationId")]
    #[param(format = Uuid)]
    conversation_id: String,
}

// The body of `setTyping`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetTypingInputBody {
    is_typing: bool,
}

// The response of `setTyping` and `setConversationViewing`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ChatOkOutputBody)]
#[serde(deny_unknown_fields)]
pub struct ChatOkOutputBody {
    pub(super) ok: bool,
}

#[utoipa::path(
    post,
    path = "/conversations/{conversationId}/typing",
    operation_id = "setTyping",
    tag = "chats",
    summary = "CHA-19: ephemeral, expires after 5 s without a refresh",
    security(("memberBearer" = [])),
    params(SetTypingPath),
    request_body = SetTypingInputBody,
    responses((status = 200, description = "OK", body = ChatOkOutputBody))
)]
pub(super) async fn set_typing(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<SetTypingPath>,
    Json(body): Json<SetTypingInputBody>,
) -> HttpResult<Json<ChatOkOutputBody>> {
    check_uuid("path.conversationId", &path.conversation_id)?;
    cases
        .set_typing(&member.user_id, &path.conversation_id, body.is_typing)
        .await?;
    Ok(Json(ChatOkOutputBody { ok: true }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use serde_json::json;

    #[tokio::test]
    async fn set_typing_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, _b, cid) = h.pair().await;
        let url = format!("/v1/conversations/{cid}/typing");
        let (st, _) = on(&h, "POST", &url, None, Some(json!({"isTyping": true}))).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "POST", &url, Some(&a), Some(json!({"isTyping": true}))).await;
        assert_eq!((st, &v["ok"]), (200, &json!(true)));
        let (st, _) = on(&h, "POST", &url, Some(&a), Some(json!({"isTyping": false}))).await;
        assert_eq!(st, 200);
        let (st, _) = on(
            &h,
            "POST",
            &url,
            Some(&h.user()),
            Some(json!({"isTyping": true})),
        )
        .await;
        assert_eq!(st, 404);
        let (st, v) = on(
            &h,
            "POST",
            "/v1/conversations/x/typing",
            Some(&a),
            Some(json!({"isTyping": true})),
        )
        .await;
        assert_eq!((st, v["code"].as_str()), (422, Some("VALIDATION_FAILED")));
    }
}
