//! `applyLeadTrader`: `POST /v1/copy/lead-applications`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::schemas::{ApplicationBody, member_id};
use crate::app::{ApplyLeadTraderInput, UseCases};

// The body of `applyLeadTrader` (CPY-1).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyLeadTraderInputBody {
    /// 3 to 32 characters after trimming
    #[schema(min_length = 3, max_length = 32)]
    nickname: String,
    /// At most 500 characters
    #[serde(default)]
    #[schema(nullable = false, max_length = 500)]
    bio: Option<String>,
    /// A file of the `files` module
    #[serde(default)]
    #[schema(nullable = false)]
    avatar_file_id: Option<Uuid>,
}

#[utoipa::path(
    post,
    path = "/copy/lead-applications",
    operation_id = "applyLeadTrader",
    tag = "copytrading",
    summary = "Apply to become a lead trader",
    security(("memberBearer" = [])),
    request_body = ApplyLeadTraderInputBody,
    responses((status = 201, description = "Created", body = ApplicationBody))
)]
pub(super) async fn apply_lead_trader(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<ApplyLeadTraderInputBody>,
) -> HttpResult<(StatusCode, Json<ApplicationBody>)> {
    let out = cases
        .apply_lead_trader(ApplyLeadTraderInput {
            member_id: member_id(&auth)?,
            nickname: body.nickname,
            bio: body.bio.unwrap_or_default(),
            avatar_file_id: body.avatar_file_id,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(out.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/copy/lead-applications answers its contract and the problem codes"]
    fn apply_lead_trader_http() {}
}
