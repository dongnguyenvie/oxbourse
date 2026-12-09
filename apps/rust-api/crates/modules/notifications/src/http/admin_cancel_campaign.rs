//! `adminCancelCampaign`: `POST /v1/admin/campaigns/{id}/cancel`.

use std::sync::Arc;

use super::schemas::AdminCampaignResponse;
use crate::app::{AdminMeta, UseCases};
use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

// The path of `adminCancelCampaign`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminCancelCampaignPath {
    #[param(format = Uuid)]
    id: String,
}

#[utoipa::path(
    post,
    path = "/admin/campaigns/{id}/cancel",
    operation_id = "adminCancelCampaign",
    tag = "admin-notifications",
    summary = "Cancel a draft, or send a scheduled campaign back to draft",
    security(("adminBearer" = [])),
    params(AdminCancelCampaignPath),
    responses((status = 200, description = "OK", body = AdminCampaignResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_cancel_campaign(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminCancelCampaignPath>,
) -> HttpResult<Json<AdminCampaignResponse>> {
    let meta = AdminMeta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    };
    cases
        .permit(
            &admin,
            "adminCancelCampaign",
            PermissionKey::CampaignWrite,
            &meta,
        )
        .await?;
    let view = cases
        .admin_cancel_campaign(&admin.admin_id, &path.id, meta)
        .await?;
    Ok(Json(view.into()))
}
