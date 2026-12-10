//! `adminCampaign`: `GET /v1/admin/campaigns/{id}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::AdminCampaignResponse;
use crate::app::{AdminMeta, UseCases};

// The path of `adminCampaign`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminCampaignPath {
    #[param(format = Uuid)]
    id: String,
}

#[utoipa::path(
    get,
    path = "/admin/campaigns/{id}",
    operation_id = "adminCampaign",
    tag = "admin-notifications",
    summary = "One campaign with its delivery stats",
    security(("adminBearer" = [])),
    params(AdminCampaignPath),
    responses((status = 200, description = "OK", body = AdminCampaignResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_campaign(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminCampaignPath>,
) -> HttpResult<Json<AdminCampaignResponse>> {
    cases
        .permit(
            &admin,
            "adminCampaign",
            PermissionKey::CampaignWrite,
            &AdminMeta {
                ip: ctx.client.ip,
                user_agent: ctx.client.user_agent,
                request_id: ctx.request_id,
            },
        )
        .await?;
    Ok(Json(cases.admin_campaign(&path.id).await?.into()))
}
