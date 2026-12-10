//! `adminGrantFaucet`: `POST /v1/admin/faucet/grants` (FCT-20).

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::FAUCET_GRANT;
use super::schemas::{FaucetGrant, asset_code, idempotency_key, invalid, positive_amount};
use crate::app::{AdminGrantFaucetInput, Issued, Meta, UseCases};

// The body of `adminGrantFaucet`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminGrantFaucetRequest {
    /// The member to credit
    #[schema(format = Uuid)]
    member_id: String,
    /// The asset code, e.g. USDT
    #[schema(max_length = 12)]
    asset: String,
    /// Minor units to credit, digits, > 0
    #[schema(pattern = r"^[0-9]{1,38}$")]
    amount: String,
}

// The response of `adminGrantFaucet`: the grant and whether the `Idempotency-Key` was used before
// (LED-20).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminGrantFaucetResponse {
    grant: FaucetGrant,
    /// True when the key was used before: this is the first result
    replayed: bool,
}

impl From<Issued> for AdminGrantFaucetResponse {
    fn from(i: Issued) -> Self {
        Self {
            grant: i.grant.into(),
            replayed: i.replayed,
        }
    }
}

#[utoipa::path(
    post,
    path = "/admin/faucet/grants",
    operation_id = "adminGrantFaucet",
    tag = "admin-faucet",
    summary = "Grant demo faucet money to a member (audited; works while paused)",
    security(("adminBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat by the same staff member returns the first grant")),
    request_body = AdminGrantFaucetRequest,
    responses(
        (status = 201, description = "Created", body = AdminGrantFaucetResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 403, description = "PERMISSION_REQUIRED, FAUCET_DISABLED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 404, description = "No such member: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "IDEMPOTENCY_CONFLICT (the key was used for another grant)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 422, description = "VALIDATION_FAILED, FAUCET_ASSET_UNAVAILABLE, FAUCET_LIMIT_EXCEEDED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn admin_grant_faucet(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    headers: HeaderMap,
    Json(body): Json<AdminGrantFaucetRequest>,
) -> HttpResult<(StatusCode, Json<AdminGrantFaucetResponse>)> {
    cases
        .require(&admin, &ctx, "adminGrantFaucet", FAUCET_GRANT)
        .await?;
    let key = idempotency_key(&headers)?;
    let member_id = body
        .member_id
        .parse()
        .map_err(|_| invalid("body.memberId", "expected string to be RFC 4122 uuid"))?;
    let asset = asset_code("body.asset", &body.asset)?;
    let amount = positive_amount("body.amount", &body.amount)?;
    let out = cases
        .admin_grant_faucet(
            &admin.admin_id,
            AdminGrantFaucetInput {
                member_id,
                asset,
                amount,
                idempotency_key: key,
            },
            Meta {
                ip: ctx.client.ip,
                user_agent: ctx.client.user_agent,
                request_id: ctx.request_id,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(out.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: POST /v1/admin/faucet/grants answers its contract and the problem codes"]
    fn admin_grant_faucet_http() {}
}
