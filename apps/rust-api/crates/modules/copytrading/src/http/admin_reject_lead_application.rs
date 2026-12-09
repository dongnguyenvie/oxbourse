//! `adminRejectLeadApplication`: `POST /v1/admin/copytrading/lead-applications/{id}/reject`
//! (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadApplicationBody, meta};
use crate::app::{AdminRejectLeadApplicationInput, UseCases};

// The path of `adminRejectLeadApplication`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminRejectLeadApplicationPath {
    id: Uuid,
}

// The body of `adminRejectLeadApplication`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminRejectLeadApplicationInputBody {
    /// Shown to the applicant, 1 to 500 characters
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

#[utoipa::path(
    post,
    path = "/admin/copytrading/lead-applications/{id}/reject",
    operation_id = "adminRejectLeadApplication",
    tag = "admin-copytrading",
    summary = "Reject a lead trader application with a reason",
    security(("adminBearer" = [])),
    params(AdminRejectLeadApplicationPath),
    request_body = AdminRejectLeadApplicationInputBody,
    responses((status = 200, description = "OK", body = AdminLeadApplicationBody))
)]
pub(super) async fn admin_reject_lead_application(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminRejectLeadApplicationPath>,
    Json(body): Json<AdminRejectLeadApplicationInputBody>,
) -> HttpResult<Json<AdminLeadApplicationBody>> {
    let out = cases
        .admin_reject_lead_application(
            &admin,
            &meta(ctx),
            AdminRejectLeadApplicationInput {
                id: path.id,
                reason: body.reason,
            },
        )
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/admin/copytrading/lead-applications/{id}/reject needs exchange:copy_write"]
    fn admin_reject_lead_application_http() {}
}
