//! `adminCampaignPreview`: `GET /v1/admin/campaigns/{id}/preview`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::app::{AdminMeta, UseCases};

// The path of `adminCampaignPreview`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminCampaignPreviewPath {
    #[param(format = Uuid)]
    id: String,
}

// `locale` of the preview query: `en` unless given (the default sits on the schema).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[schema(default = "en")]
pub enum PreviewLocale {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "vi")]
    Vi,
}

// The query of `adminCampaignPreview`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminCampaignPreviewQuery {
    #[serde(default)]
    #[param(inline)]
    locale: Option<PreviewLocale>,
}

// The response of `adminCampaignPreview`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminCampaignPreviewResponse {
    subject: String,
    html: String,
}

#[utoipa::path(
    get,
    path = "/admin/campaigns/{id}/preview",
    operation_id = "adminCampaignPreview",
    tag = "admin-notifications",
    summary = "Rendered email of a campaign",
    security(("adminBearer" = [])),
    params(AdminCampaignPreviewPath, AdminCampaignPreviewQuery),
    responses((status = 200, description = "OK", body = AdminCampaignPreviewResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_campaign_preview(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminCampaignPreviewPath>,
    Query(q): Query<AdminCampaignPreviewQuery>,
) -> HttpResult<Json<AdminCampaignPreviewResponse>> {
    let meta = AdminMeta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    };
    cases
        .permit(
            &admin,
            "adminCampaignPreview",
            PermissionKey::CampaignWrite,
            &meta,
        )
        .await?;
    let locale = q.locale.unwrap_or(PreviewLocale::En);
    let p = cases
        .admin_campaign_preview(
            &path.id,
            match locale {
                PreviewLocale::En => "en",
                PreviewLocale::Vi => "vi",
            },
        )
        .await?;
    Ok(Json(AdminCampaignPreviewResponse {
        subject: p.subject,
        html: p.html,
    }))
}
