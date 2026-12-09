//! `unsendMessage`: `POST /v1/messages/{messageId}/unsend`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::check_uuid;
use super::send_message::ChatMessageOutputBody;
use crate::app::UseCases;

// The path of `unsendMessage`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct UnsendMessagePath {
    #[serde(rename = "messageId")]
    #[param(format = Uuid)]
    message_id: String,
}

#[utoipa::path(
    post,
    path = "/messages/{messageId}/unsend",
    operation_id = "unsendMessage",
    tag = "chats",
    summary = "CHA-90..92: own message, within 15 minutes; UNSEND_EXPIRED after",
    security(("memberBearer" = [])),
    params(UnsendMessagePath),
    responses((status = 200, description = "OK", body = ChatMessageOutputBody))
)]
pub(super) async fn unsend_message(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<UnsendMessagePath>,
) -> HttpResult<Json<ChatMessageOutputBody>> {
    check_uuid("path.messageId", &path.message_id)?;
    let m = cases
        .unsend_message(&member.user_id, &path.message_id)
        .await?;
    Ok(Json(ChatMessageOutputBody { message: m.into() }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;

    #[tokio::test]
    async fn unsend_message_http() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b, cid) = h.pair().await;
        let m = h.say(&cid, &a, "oops").await;
        let url = format!("/v1/messages/{}/unsend", m.id);
        let (st, _) = on(&h, "POST", &url, None, None).await;
        assert_eq!(st, 401);
        let (st, _) = on(&h, "POST", &url, Some(&b), None).await;
        assert_eq!(st, 404, "not the sender");
        let (st, v) = on(&h, "POST", "/v1/messages/x/unsend", Some(&a), None).await;
        assert_eq!((st, v["code"].as_str()), (422, Some("VALIDATION_FAILED")));
        let (st, v) = on(&h, "POST", &url, Some(&a), None).await;
        assert_eq!(st, 200, "{v}");
        assert!(v["message"]["unsentAt"].is_string() && v["message"]["text"].is_null());
        let late = h.say(&cid, &a, "late").await;
        h.clock.advance(std::time::Duration::from_secs(16 * 60));
        let (st, v) = on(
            &h,
            "POST",
            &format!("/v1/messages/{}/unsend", late.id),
            Some(&a),
            None,
        )
        .await;
        assert_eq!((st, v["code"].as_str()), (400, Some("UNSEND_EXPIRED")));
    }
}
