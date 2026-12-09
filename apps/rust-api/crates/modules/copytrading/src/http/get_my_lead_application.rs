//! `getMyLeadApplication`: `GET /v1/copy/lead-applications/me`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::schemas::{ApplicationBody, member_id};
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/copy/lead-applications/me",
    operation_id = "getMyLeadApplication",
    tag = "copytrading",
    summary = "My latest lead trader application",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = ApplicationBody))
)]
pub(super) async fn get_my_lead_application(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
) -> HttpResult<Json<ApplicationBody>> {
    let out = cases.get_my_lead_application(member_id(&auth)?).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/copy/lead-applications/me answers its contract and the problem codes"]
    fn get_my_lead_application_http() {}
}
