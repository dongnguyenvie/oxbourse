//! `adminCreateCampaign`: `POST /v1/admin/campaigns`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};

use super::schemas::{AdminCampaignResponse, CampaignContentRequest};
use crate::app::{AdminMeta, UseCases};

#[utoipa::path(
    post,
    path = "/admin/campaigns",
    operation_id = "adminCreateCampaign",
    tag = "admin-notifications",
    summary = "Create a draft campaign",
    security(("adminBearer" = [])),
    request_body = CampaignContentRequest,
    responses((status = 201, description = "Created", body = AdminCampaignResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_create_campaign(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Json(body): Json<CampaignContentRequest>,
) -> HttpResult<(StatusCode, Json<AdminCampaignResponse>)> {
    let meta = AdminMeta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    };
    cases
        .permit(
            &admin,
            "adminCreateCampaign",
            PermissionKey::CampaignWrite,
            &meta,
        )
        .await?;
    let content = body.into_domain()?;
    let view = cases
        .admin_create_campaign(&admin.admin_id, content, meta)
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}
