//! `myIdentities`: `GET /v1/me/identities`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::{ConsentedMember, MemberIdentity};
use crate::app::UseCases;

// Lists the sign-in methods, oldest first.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MyIdentitiesResponse {
    #[schema(nullable = true)]
    identities: Vec<MemberIdentity>,
}

#[utoipa::path(
    get,
    path = "/me/identities",
    operation_id = "myIdentities",
    tag = "users",
    summary = "My sign-in methods",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = MyIdentitiesResponse), oxb_kernel_http::openapi::Unauthorized)
)]
pub(super) async fn my_identities(
    State(cases): State<Arc<UseCases>>,
    member: ConsentedMember,
) -> HttpResult<Json<MyIdentitiesResponse>> {
    let rows = cases.my_identities(&member.user_id).await?;
    Ok(Json(MyIdentitiesResponse {
        identities: rows.into_iter().map(Into::into).collect(),
    }))
}
