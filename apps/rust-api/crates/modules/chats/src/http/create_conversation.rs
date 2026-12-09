//! `createConversation`: `POST /v1/conversations`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{ChatConversation, check_uuid};
use crate::app::UseCases;

// The body of `createConversation`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateConversationInputBody {
    /// The member to talk to
    #[schema(format = Uuid)]
    member_id: String,
}

// The response of `createConversation`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CreateConversationOutput)]
#[serde(deny_unknown_fields)]
pub struct CreateConversationOutput {
    conversation: ChatConversation,
}

#[utoipa::path(
    post,
    path = "/conversations",
    operation_id = "createConversation",
    tag = "chats",
    summary = "CHA-123..126: opens or returns the 1-1 conversation with a member; INVALID_TARGET for oneself, NOT_FOUND for an unknown or inactive member, CHAT_NOT_ALLOWED when the conversation gate refuses, RATE_LIMITED",
    security(("memberBearer" = [])),
    request_body = CreateConversationInputBody,
    responses((status = 200, description = "OK", body = CreateConversationOutput))
)]
pub(super) async fn create_conversation(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<CreateConversationInputBody>,
) -> HttpResult<Json<CreateConversationOutput>> {
    check_uuid("body.memberId", &body.member_id)?;
    let c = cases
        .create_conversation(&member.user_id, &body.member_id)
        .await?;
    Ok(Json(CreateConversationOutput {
        conversation: c.into(),
    }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use oxb_kernel_core::ids;
    use serde_json::json;

    #[tokio::test]
    async fn create_conversation_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b) = (h.user(), h.user());
        let (st, _) = on(
            &h,
            "POST",
            "/v1/conversations",
            None,
            Some(json!({"memberId": b})),
        )
        .await;
        assert_eq!(st, 401);
        let (st, v) = on(
            &h,
            "POST",
            "/v1/conversations",
            Some(&a),
            Some(json!({"memberId": b})),
        )
        .await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(v["conversation"]["otherUserId"], b);
        let (_, again) = on(
            &h,
            "POST",
            "/v1/conversations",
            Some(&a),
            Some(json!({"memberId": b})),
        )
        .await;
        assert_eq!(again["conversation"]["id"], v["conversation"]["id"]);
        let (st, v) = on(
            &h,
            "POST",
            "/v1/conversations",
            Some(&a),
            Some(json!({"memberId": a})),
        )
        .await;
        assert_eq!((st, v["code"].as_str()), (400, Some("INVALID_TARGET")));
        let (st, v) = on(
            &h,
            "POST",
            "/v1/conversations",
            Some(&a),
            Some(json!({"memberId": "x"})),
        )
        .await;
        assert_eq!((st, v["code"].as_str()), (422, Some("VALIDATION_FAILED")));
        let (st, _) = on(
            &h,
            "POST",
            "/v1/conversations",
            Some(&a),
            Some(json!({"memberId": ids::new_string()})),
        )
        .await;
        assert_eq!(st, 404);
        let (st, _) = on(&h, "POST", "/v1/conversations", Some(&a), Some(json!({}))).await;
        assert_eq!(st, 422);
        *h.gate.0.lock().unwrap() = false;
        let c = h.user();
        let (st, v) = on(
            &h,
            "POST",
            "/v1/conversations",
            Some(&a),
            Some(json!({"memberId": c})),
        )
        .await;
        assert_eq!((st, v["code"].as_str()), (403, Some("CHAT_NOT_ALLOWED")));
    }
}
