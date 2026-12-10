//! `adminSupportRequest`: `GET /v1/admin/support-requests/{id}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::SupportRequest;
use crate::app::UseCases;

// The path of `adminSupportRequest`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminSupportRequestPath {
    #[param(format = Uuid)]
    id: String,
}

// The response of `adminSupportRequest` and `adminCloseSupportRequest`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminSupportRequestResponse {
    pub(super) request: SupportRequest,
}

#[utoipa::path(
    get,
    path = "/admin/support-requests/{id}",
    operation_id = "adminSupportRequest",
    tag = "admin-support",
    summary = "One support request",
    security(("adminBearer" = [])),
    params(AdminSupportRequestPath),
    responses((status = 200, description = "OK", body = AdminSupportRequestResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_support_request(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminSupportRequestPath>,
) -> HttpResult<Json<AdminSupportRequestResponse>> {
    cases
        .require(
            &admin,
            &ctx,
            "adminSupportRequest",
            PermissionKey::SupportRead,
        )
        .await?;
    let row = cases.admin_support_request(&path.id).await?;
    Ok(Json(AdminSupportRequestResponse {
        request: row.into(),
    }))
}
