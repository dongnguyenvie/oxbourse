//! `adminUpdateCampaign`: `PUT /v1/admin/campaigns/{id}`.

use std::sync::Arc;

use super::schemas::{AdminCampaignResponse, CampaignContentRequest};
use crate::app::{AdminMeta, UseCases};
use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

// The path of `adminUpdateCampaign`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminUpdateCampaignPath {
    #[param(format = Uuid)]
    id: String,
}

#[utoipa::path(
    put,
    path = "/admin/campaigns/{id}",
    operation_id = "adminUpdateCampaign",
    tag = "admin-notifications",
    summary = "Change a draft campaign",
    security(("adminBearer" = [])),
    params(AdminUpdateCampaignPath),
    request_body = CampaignContentRequest,
    responses((status = 200, description = "OK", body = AdminCampaignResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_update_campaign(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminUpdateCampaignPath>,
    Json(body): Json<CampaignContentRequest>,
) -> HttpResult<Json<AdminCampaignResponse>> {
    let meta = AdminMeta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    };
    cases
        .permit(
            &admin,
            "adminUpdateCampaign",
            PermissionKey::CampaignWrite,
            &meta,
        )
        .await?;
    let content = body.into_domain()?;
    let view = cases
        .admin_update_campaign(&admin.admin_id, &path.id, content, meta)
        .await?;
    Ok(Json(view.into()))
}
