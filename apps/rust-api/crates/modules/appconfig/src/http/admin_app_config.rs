//! `adminAppConfig`: `GET /v1/admin/app-config`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};

use super::schemas::{AdminAppConfigResponse, meta};
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/admin/app-config",
    operation_id = "adminAppConfig",
    tag = "admin-appconfig",
    summary = "App settings",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = AdminAppConfigResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired)
)]
pub(super) async fn admin_app_config(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<AdminAppConfigResponse>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminAppConfig",
            PermissionKey::AppConfigWrite,
        )
        .await?;
    let settings = cases.admin_app_config().await?;
    Ok(Json(AdminAppConfigResponse {
        app_config: settings.into(),
    }))
}
