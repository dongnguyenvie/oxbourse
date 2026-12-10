//! `adminTestSendCampaign`: `POST /v1/admin/campaigns/{id}/test-send`.

use std::sync::Arc;

use super::schemas::{CampaignLocaleChoice, OkAckResponse};
use crate::app::{AdminMeta, UseCases};
use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

// The path of `adminTestSendCampaign`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminTestSendCampaignPath {
    #[param(format = Uuid)]
    id: String,
}

// The body of `adminTestSendCampaign`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminTestSendCampaignRequest {
    #[schema(inline)]
    locale: CampaignLocaleChoice,
}

#[utoipa::path(
    post,
    path = "/admin/campaigns/{id}/test-send",
    operation_id = "adminTestSendCampaign",
    tag = "admin-notifications",
    summary = "Send the campaign to the admin's own address",
    security(("adminBearer" = [])),
    params(AdminTestSendCampaignPath),
    request_body = AdminTestSendCampaignRequest,
    responses((status = 200, description = "OK", body = OkAckResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_test_send_campaign(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminTestSendCampaignPath>,
    Json(body): Json<AdminTestSendCampaignRequest>,
) -> HttpResult<Json<OkAckResponse>> {
    let meta = AdminMeta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    };
    cases
        .permit(
            &admin,
            "adminTestSendCampaign",
            PermissionKey::CampaignWrite,
            &meta,
        )
        .await?;
    cases
        .admin_test_send_campaign(&admin.admin_id, &path.id, body.locale.as_str(), meta)
        .await?;
    Ok(Json(OkAckResponse::new(true)))
}
