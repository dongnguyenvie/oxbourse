//! `markConversationRead`: `POST /v1/conversations/{conversationId}/read`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::realtime::ChatReadReceipt;
use super::schemas::check_uuid;
use crate::app::UseCases;

// The path of `markConversationRead`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct MarkConversationReadPath {
    #[serde(rename = "conversationId")]
    #[param(format = Uuid)]
    conversation_id: String,
}

// The body of `markConversationRead`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarkConversationReadInputBody {
    /// The newest message the member has seen
    #[schema(format = Uuid)]
    message_id: String,
}

// The response of `markConversationRead`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkConversationReadOutputBody {
    receipt: ChatReadReceipt,
}

#[utoipa::path(
    post,
    path = "/conversations/{conversationId}/read",
    operation_id = "markConversationRead",
    tag = "chats",
    summary = "CHA-17: moves the read position forward only",
    security(("memberBearer" = [])),
    params(MarkConversationReadPath),
    request_body = MarkConversationReadInputBody,
    responses((status = 200, description = "OK", body = MarkConversationReadOutputBody))
)]
pub(super) async fn mark_conversation_read(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<MarkConversationReadPath>,
    Json(body): Json<MarkConversationReadInputBody>,
) -> HttpResult<Json<MarkConversationReadOutputBody>> {
    check_uuid("path.conversationId", &path.conversation_id)?;
    check_uuid("body.messageId", &body.message_id)?;
    let receipt = cases
        .mark_conversation_read(&member.user_id, &path.conversation_id, &body.message_id)
        .await?;
    Ok(Json(MarkConversationReadOutputBody {
        receipt: receipt.into(),
    }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use oxb_kernel_core::ids;
    use serde_json::json;

    #[tokio::test]
    async fn mark_conversation_read_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b, cid) = h.pair().await;
        let m = h.say(&cid, &a, "hi").await;
        let url = format!("/v1/conversations/{cid}/read");
        let body = json!({"messageId": m.id});
        let (st, _) = on(&h, "POST", &url, None, Some(body.clone())).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "POST", &url, Some(&b), Some(body)).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(v["receipt"]["lastReadMessageId"], m.id);
        let (st, v) = on(&h, "POST", &url, Some(&b), Some(json!({"messageId": "x"}))).await;
        assert_eq!((st, v["code"].as_str()), (422, Some("VALIDATION_FAILED")));
        let (st, _) = on(
            &h,
            "POST",
            &url,
            Some(&b),
            Some(json!({"messageId": ids::new_string()})),
        )
        .await;
        assert_eq!(st, 404);
        let (st, _) = on(
            &h,
            "POST",
            &url,
            Some(&h.user()),
            Some(json!({"messageId": m.id})),
        )
        .await;
        assert_eq!(st, 404);
    }
}
