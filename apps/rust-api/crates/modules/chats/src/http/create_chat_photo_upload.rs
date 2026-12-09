//! `createChatPhotoUpload`: `POST /v1/chat-uploads/photos`.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::invalid;
use crate::app::{CreateChatPhotoUploadInput, UseCases};

// The body of `createChatPhotoUpload`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateChatUploadInputBody {
    /// image/jpeg, image/png or image/heic
    content_type: String,
    #[schema(format = Int64, minimum = 1)]
    size_bytes: i64,
}

// A presigned PUT for a chat photo.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatUploadSlot {
    /// Pass back as photoUploadId in sendMessage after the PUT succeeds
    upload_id: String,
    /// Presigned PUT URL; send the same Content-Type and Content-Length
    upload_url: String,
    expires_at: DateTime<Utc>,
}

#[utoipa::path(
    post,
    path = "/chat-uploads/photos",
    operation_id = "createChatPhotoUpload",
    tag = "chats",
    summary = "CHA-7 step 1: presigned PUT for a private chat photo",
    security(("memberBearer" = [])),
    request_body = CreateChatUploadInputBody,
    responses((status = 200, description = "OK", body = ChatUploadSlot))
)]
pub(super) async fn create_chat_photo_upload(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<CreateChatUploadInputBody>,
) -> HttpResult<Json<ChatUploadSlot>> {
    if body.size_bytes < 1 {
        return Err(invalid("body.sizeBytes", "expected number >= 1").into());
    }
    let slot = cases
        .create_chat_photo_upload(
            &member.user_id,
            CreateChatPhotoUploadInput {
                content_type: body.content_type,
                size_bytes: body.size_bytes,
            },
        )
        .await?;
    Ok(Json(ChatUploadSlot {
        upload_id: slot.upload_id,
        upload_url: slot.upload_url,
        expires_at: slot.expires_at,
    }))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use serde_json::json;

    #[tokio::test]
    async fn create_chat_photo_upload_http() {
        let Some(h) = Harness::with_db() else { return };
        let a = h.user();
        let url = "/v1/chat-uploads/photos";
        let ok = json!({"contentType": "image/jpeg", "sizeBytes": 1024});
        let (st, _) = on(&h, "POST", url, None, Some(ok.clone())).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "POST", url, Some(&a), Some(ok)).await;
        assert_eq!(st, 200, "{v}");
        assert!(
            v["uploadId"].is_string() && v["uploadUrl"].is_string() && v["expiresAt"].is_string()
        );
        for (b, status, code) in [
            (
                json!({"contentType": "image/gif", "sizeBytes": 1024}),
                400,
                "PHOTO_UNSUPPORTED",
            ),
            (
                json!({"contentType": "image/jpeg", "sizeBytes": 10 * 1024 * 1024 + 1}),
                400,
                "PHOTO_UNSUPPORTED",
            ),
            (
                json!({"contentType": "image/jpeg", "sizeBytes": 0}),
                422,
                "VALIDATION_FAILED",
            ),
        ] {
            let (st, v) = on(&h, "POST", url, Some(&a), Some(b.clone())).await;
            assert_eq!((st, v["code"].as_str()), (status, Some(code)), "{b}");
        }
    }
}
