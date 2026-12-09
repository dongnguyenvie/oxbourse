//! `createFaucetTopup`: `POST /v1/faucet/topups` (FCT-10).

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{FaucetGrantOutput, asset_code, idempotency_key, positive_amount};
use crate::app::{CreateFaucetTopupInput, UseCases};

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

#[utoipa::path(
    post,
    path = "/faucet/topups",
    operation_id = "createFaucetTopup",
    tag = "faucet",
    summary = "Top up the real funding wallet from the demo faucet, within the caps and rate limit",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the first grant (XAP-2)")),
    request_body = CreateFaucetTopupRequest,
    responses((status = 201, description = "Created", body = FaucetGrantOutput), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn create_faucet_topup(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    headers: HeaderMap,
    Json(body): Json<CreateFaucetTopupRequest>,
) -> HttpResult<(StatusCode, Json<FaucetGrantOutput>)> {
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
    #[ignore = "test ticket: http: POST /v1/faucet/topups answers its contract and the problem codes"]
    fn create_faucet_topup_http() {}
}
