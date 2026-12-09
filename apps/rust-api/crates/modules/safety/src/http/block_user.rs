//! `blockUser`: `POST /v1/safety/blocks` (SAF-1..7).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{SafetyOkOutputBody, uuid_error};
use crate::app::UseCases;

// The member to block.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = BlockUserInput)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockUserInputBody {
    #[schema(format = Uuid)]
    user_id: String,
}

#[utoipa::path(
    post,
    path = "/safety/blocks",
    operation_id = "blockUser",
    tag = "safety",
    summary = "Blocks a member; idempotent, no unblock (SAF-1..7)",
    request_body = BlockUserInputBody,
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = SafetyOkOutputBody))
)]
pub(super) async fn block_user(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    Json(body): Json<BlockUserInputBody>,
) -> HttpResult<Json<SafetyOkOutputBody>> {
    if !ids::valid(&body.user_id) {
        return Err(AppError::validation([uuid_error("body.userId")]).into());
    }
    cases.block_user(&m.user_id, &body.user_id).await?;
    Ok(Json(SafetyOkOutputBody::new()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::on;

    #[tokio::test]
    async fn block_user_http() {
        let Some(h) = Harness::with_db() else { return };
        let (me, other) = (h.member(), h.member());
        let path = "/v1/safety/blocks";
        let (s, _) = on(&h, "POST", path, None, Some(json!({"userId": other}))).await;
        assert_eq!(s, 401);
        let (s, b) = on(&h, "POST", path, Some(&me), Some(json!({"userId": "nope"}))).await;
        assert_eq!(s, 422, "{b}");
        let (s, b) = on(&h, "POST", path, Some(&me), Some(json!({"userId": me}))).await;
        assert_eq!((s, b["code"].as_str()), (400, Some("INVALID_TARGET")));
        let (s, b) = on(
            &h,
            "POST",
            path,
            Some(&me),
            Some(json!({"userId": new_id()})),
        )
        .await;
        assert_eq!((s, b["code"].as_str()), (404, Some("NOT_FOUND")));
        for _ in 0..2 {
            let (s, b) = on(&h, "POST", path, Some(&me), Some(json!({"userId": other}))).await;
            assert_eq!((s, &b), (200, &json!({"ok": true})));
        }
        assert_eq!(h.repo.blocks.lock().unwrap().len(), 1);
    }
}
