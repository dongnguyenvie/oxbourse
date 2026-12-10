//! `adminCloseSupportRequest`: `POST /v1/admin/support-requests/{id}/close`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::admin_support_request::AdminSupportRequestResponse;
use super::schemas::invalid;
use crate::app::{AdminCloseSupportRequestInput, Meta, UseCases};
use crate::domain::NOTE_MAX;

// The path of `adminCloseSupportRequest`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminCloseSupportRequestPath {
    #[param(format = Uuid)]
    id: String,
}

// The body of `adminCloseSupportRequest`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminCloseSupportRequestRequest {
    #[serde(default)]
    #[schema(max_length = 2000, nullable = false)]
    note: Option<String>,
    /// Email the note to the requester in their language; needs a note
    #[serde(default)]
    #[schema(nullable = false)]
    reply_to_member: Option<bool>,
}

#[utoipa::path(
    post,
    path = "/admin/support-requests/{id}/close",
    operation_id = "adminCloseSupportRequest",
    tag = "admin-support",
    summary = "Close a support request, optionally replying to the requester",
    security(("adminBearer" = [])),
    params(AdminCloseSupportRequestPath),
    request_body = AdminCloseSupportRequestRequest,
    responses((status = 200, description = "OK", body = AdminSupportRequestResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_close_support_request(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminCloseSupportRequestPath>,
    Json(body): Json<AdminCloseSupportRequestRequest>,
) -> HttpResult<Json<AdminSupportRequestResponse>> {
    cases
        .require(
            &admin,
            &ctx,
            "adminCloseSupportRequest",
            PermissionKey::SupportReply,
        )
        .await?;
    let note = body.note.unwrap_or_default();
    if note.chars().count() > NOTE_MAX {
        return Err(invalid("body.note", "expected length <= 2000").into());
    }
    let row = cases
        .admin_close_support_request(
            &admin.admin_id,
            AdminCloseSupportRequestInput {
                id: path.id,
                note,
                reply_to_member: body.reply_to_member.unwrap_or(false),
            },
            Meta {
                ip: ctx.client.ip,
                user_agent: ctx.client.user_agent,
                request_id: ctx.request_id,
            },
        )
        .await?;
    Ok(Json(AdminSupportRequestResponse {
        request: row.into(),
    }))
}
