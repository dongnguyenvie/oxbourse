//! `adminScheduleCampaign`: `POST /v1/admin/campaigns/{id}/schedule`.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::schemas::AdminCampaignResponse;
use crate::app::{AdminMeta, UseCases};

// The path of `adminScheduleCampaign`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminScheduleCampaignPath {
    #[param(format = Uuid)]
    id: String,
}

// The body of `adminScheduleCampaign`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminScheduleCampaignRequest {
    scheduled_at: DateTime<Utc>,
}

#[utoipa::path(
    post,
    path = "/admin/campaigns/{id}/schedule",
    operation_id = "adminScheduleCampaign",
    tag = "admin-notifications",
    summary = "Schedule a draft campaign",
    security(("adminBearer" = [])),
    params(AdminScheduleCampaignPath),
    request_body = AdminScheduleCampaignRequest,
    responses((status = 200, description = "OK", body = AdminCampaignResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_schedule_campaign(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminScheduleCampaignPath>,
    Json(body): Json<AdminScheduleCampaignRequest>,
) -> HttpResult<Json<AdminCampaignResponse>> {
    let meta = AdminMeta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    };
    cases
        .permit(
            &admin,
            "adminScheduleCampaign",
            PermissionKey::CampaignWrite,
            &meta,
        )
        .await?;
    let view = cases
        .admin_schedule_campaign(&admin.admin_id, &path.id, body.scheduled_at, meta)
        .await?;
    Ok(Json(view.into()))
}
