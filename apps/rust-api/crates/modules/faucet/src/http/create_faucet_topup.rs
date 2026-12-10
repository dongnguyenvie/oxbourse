//! `createFaucetTopup`: `POST /v1/faucet/topups` (FCT-10).

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{FaucetGrant, asset_code, idempotency_key, positive_amount};
use crate::app::{CreateFaucetTopupInput, Issued, UseCases};

// The body of `createFaucetTopup`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateFaucetTopupRequest {
    /// The asset code, e.g. USDT
    #[schema(max_length = 12)]
    asset: String,
    /// Minor units to credit, digits, > 0
    #[schema(pattern = r"^[0-9]{1,38}$")]
    amount: String,
}

// The response of `createFaucetTopup`: the grant and whether the `Idempotency-Key` was used before
// (LED-20).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateFaucetTopupResponse {
    grant: FaucetGrant,
    /// True when the key was used before: this is the first result
    replayed: bool,
}

impl From<Issued> for CreateFaucetTopupResponse {
    fn from(i: Issued) -> Self {
        Self {
            grant: i.grant.into(),
            replayed: i.replayed,
        }
    }
}

#[utoipa::path(
    post,
    path = "/faucet/topups",
    operation_id = "createFaucetTopup",
    tag = "faucet",
    summary = "Top up the real funding wallet from the demo faucet, within the caps and rate limit",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the first grant (XAP-2)")),
    request_body = CreateFaucetTopupRequest,
    responses(
        (status = 201, description = "Created", body = CreateFaucetTopupResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 403, description = "FAUCET_DISABLED, FAUCET_PAUSED, CONSENT_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "IDEMPOTENCY_CONFLICT (the key was used for another grant)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 422, description = "VALIDATION_FAILED, FAUCET_ASSET_UNAVAILABLE, FAUCET_LIMIT_EXCEEDED (limit and remaining in extra)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::RateLimited
    )
)]
pub(super) async fn create_faucet_topup(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    headers: HeaderMap,
    Json(body): Json<CreateFaucetTopupRequest>,
) -> HttpResult<(StatusCode, Json<CreateFaucetTopupResponse>)> {
    let key = idempotency_key(&headers)?;
    let asset = asset_code("body.asset", &body.asset)?;
    let amount = positive_amount("body.amount", &body.amount)?;
    let out = cases
        .create_faucet_topup(
            &member.user_id,
            CreateFaucetTopupInput {
                asset,
                amount,
                idempotency_key: key,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(out.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: POST /v1/faucet/topups answers its contract and the problem codes"]
    fn create_faucet_topup_http() {}
}
