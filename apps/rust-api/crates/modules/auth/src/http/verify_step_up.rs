//! `verifyStepUp`: `POST /v1/auth/step-up/verify` (SEC-9).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{check_max, check_uuid};
use crate::app::UseCases;

// A step-up code.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifyStepUpRequest {
    #[schema(format = Uuid)]
    challenge_id: String,
    #[schema(max_length = 16)]
    code: String,
}

// The step-up proof of this session: guarded operations pass until it expires.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifyStepUpResponse {
    expires_at: DateTime<Utc>,
}

#[utoipa::path(
    post,
    path = "/auth/step-up/verify",
    operation_id = "verifyStepUp",
    tag = "auth",
    summary = "Confirm a step-up code for this session (5 minutes)",
    security(("memberBearer" = [])),
    request_body = VerifyStepUpRequest,
    responses((status = 200, description = "OK", body = VerifyStepUpResponse))
)]
pub(super) async fn verify_step_up(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(me): MemberAuth,
    Json(body): Json<VerifyStepUpRequest>,
) -> HttpResult<Json<VerifyStepUpResponse>> {
    check_uuid("body.challengeId", &body.challenge_id)?;
    check_max("body.code", &body.code, 16)?;
    let expires_at = cases
        .verify_step_up(&me, &body.challenge_id, &body.code)
        .await?;
    Ok(Json(VerifyStepUpResponse { expires_at }))
}
