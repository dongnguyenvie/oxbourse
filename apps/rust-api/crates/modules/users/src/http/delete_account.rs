//! `deleteAccount`: `POST /v1/me/deletion`, open before consent (ACC-60, ACC-27).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::app::{AccountDeletion, UseCases};
use crate::domain::DELETION_REASON_MAX;

// The optional reason of the deletion.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteAccountRequest {
    #[schema(max_length = 500, nullable = false)]
    reason: Option<String>,
}

// When the account was deleted and when the purge removes it (ACC-61).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AccountDeletion)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountDeletionBody {
    deleted_at: DateTime<Utc>,
    purge_at: DateTime<Utc>,
}

// Says when the purge removes the data (ACC-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteAccountResponse {
    deletion: AccountDeletionBody,
}

impl From<AccountDeletion> for DeleteAccountResponse {
    fn from(d: AccountDeletion) -> Self {
        Self {
            deletion: AccountDeletionBody {
                deleted_at: d.deleted_at,
                purge_at: d.purge_at,
            },
        }
    }
}

#[utoipa::path(
    post,
    path = "/me/deletion",
    operation_id = "deleteAccount",
    tag = "users",
    summary = "Delete my account",
    security(("memberBearer" = [])),
    request_body = DeleteAccountRequest,
    responses((status = 200, description = "OK", body = DeleteAccountResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn delete_account(
    State(cases): State<Arc<UseCases>>,
    MemberAuthSkipConsent(member): MemberAuthSkipConsent,
    Json(body): Json<DeleteAccountRequest>,
) -> HttpResult<Json<DeleteAccountResponse>> {
    if body
        .reason
        .as_deref()
        .is_some_and(|r| r.chars().count() > DELETION_REASON_MAX)
    {
        return Err(AppError::validation([FieldError::new(
            "body.reason",
            "expected length <= 500",
        )])
        .into());
    }
    let out = cases
        .delete_account(&member.user_id, body.reason.as_deref())
        .await?;
    Ok(Json(out.into()))
}
