//! `sendMessage`: `POST /v1/conversations/{conversationId}/messages`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{ChatMessage, check_uuid, invalid};
use crate::app::{SendMessageInput, UseCases};

// The path of `sendMessage`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct SendMessagePath {
    #[serde(rename = "conversationId")]
    #[param(format = Uuid)]
    conversation_id: String,
}

// The body of `sendMessage`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendMessageInputBody {
    /// Client-made id; a repeat returns the first message (CHA-9)
    #[schema(min_length = 1, max_length = 64)]
    client_message_id: String,
    /// The text, at most 1000 characters after trimming (CHA-6)
    #[serde(default)]
    #[schema(nullable = false)]
    text: Option<String>,
    /// The upload id of a chat photo (CHA-7); not together with a text
    #[serde(default)]
    #[schema(format = Uuid, nullable = false)]
    photo_upload_id: Option<String>,
}

// The response of `sendMessage`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ChatMessageOutputBody)]
#[serde(deny_unknown_fields)]
pub struct ChatMessageOutputBody {
    pub(super) message: ChatMessage,
}

#[utoipa::path(
    post,
    path = "/conversations/{conversationId}/messages",
    operation_id = "sendMessage",
    tag = "chats",
    summary = "CHA-5..9: text or photo; idempotent on clientMessageId; rate limited (CHA-30, CHA-31); NOT_FOUND outside an open conversation of the caller (CHA-29)",
    security(("memberBearer" = [])),
    params(SendMessagePath),
    request_body = SendMessageInputBody,
    responses((status = 200, description = "OK", body = ChatMessageOutputBody))
)]
pub(super) async fn send_message(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<SendMessagePath>,
    Json(body): Json<SendMessageInputBody>,
) -> HttpResult<Json<ChatMessageOutputBody>> {
    check_uuid("path.conversationId", &path.conversation_id)?;
    let n = body.client_message_id.chars().count();
    if n < 1 {
        return Err(invalid("body.clientMessageId", "expected length >= 1").into());
    }
    if n > 64 {
        return Err(invalid("body.clientMessageId", "expected length <= 64").into());
    }
    if let Some(p) = body.photo_upload_id.as_deref().filter(|p| !p.is_empty()) {
        check_uuid("body.photoUploadId", p)?;
    }
    let m = cases
        .send_message(
            &member.user_id,
            &path.conversation_id,
            SendMessageInput {
                client_message_id: body.client_message_id,
                text: body.text,
                photo_upload_id: body.photo_upload_id,
            },
        )
        .await?;
    Ok(Json(ChatMessageOutputBody { message: m.into() }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use oxb_kernel_core::ids;
    use serde_json::json;

    #[tokio::test]
    async fn send_message_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, _b, cid) = h.pair().await;
        let url = format!("/v1/conversations/{cid}/messages");
        let body = json!({"clientMessageId": "c-1", "text": "hello"});
        let (st, _) = on(&h, "POST", &url, None, Some(body.clone())).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "POST", &url, Some(&a), Some(body.clone())).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(
            (
                v["message"]["text"].as_str(),
                v["message"]["status"].as_str()
            ),
            (Some("hello"), Some("SENT"))
        );
        let (_, again) = on(&h, "POST", &url, Some(&a), Some(body)).await;
        assert_eq!(again["message"]["id"], v["message"]["id"]);
        let cases = [
            (json!({"clientMessageId": "c-2"}), 400, "MESSAGE_EMPTY"),
            (
                json!({"clientMessageId": "c-2", "text": "x".repeat(1001)}),
                400,
                "MESSAGE_TOO_LONG",
            ),
            (
                json!({"clientMessageId": "", "text": "x"}),
                422,
                "VALIDATION_FAILED",
            ),
            (
                json!({"clientMessageId": "x".repeat(65), "text": "x"}),
                422,
                "VALIDATION_FAILED",
            ),
            (
                json!({"clientMessageId": "c-2", "photoUploadId": "x"}),
                422,
                "VALIDATION_FAILED",
            ),
            (
                json!({"clientMessageId": "c-2", "text": "x", "photoUploadId": ids::new_string()}),
                400,
                "PHOTO_UNSUPPORTED",
            ),
        ];
        for (b, status, code) in cases {
            let (st, v) = on(&h, "POST", &url, Some(&a), Some(b.clone())).await;
            assert_eq!((st, v["code"].as_str()), (status, Some(code)), "{b}");
        }
        let (st, _) = on(
            &h,
            "POST",
            &url,
            Some(&h.user()),
            Some(json!({"clientMessageId": "z", "text": "x"})),
        )
        .await;
        assert_eq!(st, 404);
    }
}
