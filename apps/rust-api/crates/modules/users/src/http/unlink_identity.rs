//! `unlinkIdentity`: `DELETE /v1/me/identities/{id}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::ids;
use oxb_kernel_http::{HttpResult, Json, OkOutputBody, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{ConsentedMember, invalid};
use crate::app::UseCases;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct UnlinkIdentityPath {
    #[param(format = Uuid)]
    id: String,
}

#[utoipa::path(
    delete,
    path = "/me/identities/{id}",
    operation_id = "unlinkIdentity",
    tag = "users",
    summary = "Unlink a sign-in method",
    params(UnlinkIdentityPath),
    security(("memberBearer" = [])),
    description = "Needs an email OTP step-up within the last 5 minutes (SEC-9): 403 `STEP_UP_REQUIRED` otherwise.",
    responses((status = 200, description = "OK", body = OkOutputBody))
)]
pub(super) async fn unlink_identity(
    State(cases): State<Arc<UseCases>>,
    member: ConsentedMember,
    Path(path): Path<UnlinkIdentityPath>,
) -> HttpResult<Json<OkOutputBody>> {
    member.require_step_up(&cases).await?;
    if !ids::valid(&path.id) {
        return Err(invalid("path.id", "expected string to be RFC 4122 uuid").into());
    }
    cases.unlink_identity(&member.user_id, &path.id).await?;
    Ok(Json(OkOutputBody::new(true)))
}
