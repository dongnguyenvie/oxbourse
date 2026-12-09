//! `adminCampaignAudience`: `GET /v1/admin/campaign-audiences`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::SegmentChoice;
use crate::app::{AdminMeta, UseCases};

// The query of `adminCampaignAudience`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminCampaignAudienceQuery {
    #[serde(default)]
    #[param(inline)]
    segment: Option<SegmentChoice>,
}

// The response of `adminCampaignAudience`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminCampaignAudienceResponse {
    #[schema(format = Int64)]
    count: i64,
}

#[utoipa::path(
    get,
    path = "/admin/campaign-audiences",
    operation_id = "adminCampaignAudience",
    tag = "admin-notifications",
    summary = "Members a segment would reach now",
    security(("adminBearer" = [])),
    params(AdminCampaignAudienceQuery),
    responses((status = 200, description = "OK", body = AdminCampaignAudienceResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_campaign_audience(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminCampaignAudienceQuery>,
) -> HttpResult<Json<AdminCampaignAudienceResponse>> {
    cases
        .permit(
            &admin,
            "adminCampaignAudience",
            PermissionKey::CampaignWrite,
            &AdminMeta {
                ip: ctx.client.ip,
                user_agent: ctx.client.user_agent,
                request_id: ctx.request_id,
            },
        )
        .await?;
    let segment = q.segment.unwrap_or(SegmentChoice::AllOptedIn);
    let count = cases.admin_campaign_audience(segment.into()).await?;
    Ok(Json(AdminCampaignAudienceResponse {
        count: i64::try_from(count).unwrap_or(i64::MAX),
    }))
}
