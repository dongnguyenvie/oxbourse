//! `applyLeadTrader`: `POST /v1/copy/lead-applications`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::schemas::{LeadApplicationResponse, member_id};
use crate::app::{ApplyLeadTraderInput, UseCases};

// The body of `applyLeadTrader` (CPY-1).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyLeadTraderRequest {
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
    request_body = ApplyLeadTraderRequest,
    responses(
        (status = 201, description = "Created", body = LeadApplicationResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 403, description = "The requirements of CPY-1 are not met, one detail per unmet one: LEAD_NOT_ELIGIBLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "LEAD_ALREADY (I have a portfolio), LEAD_APPLICATION_PENDING, LEAD_NICKNAME_TAKEN", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn apply_lead_trader(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<ApplyLeadTraderRequest>,
) -> HttpResult<(StatusCode, Json<LeadApplicationResponse>)> {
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

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_applications_and_their_review`, OXB-9.11).
