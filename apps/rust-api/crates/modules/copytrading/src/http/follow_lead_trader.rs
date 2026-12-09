//! `followLeadTrader`: `POST /v1/copy/follows`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::copy_wallet_schemas::{CopyModeChoice, CopyWalletBody, minor};
use super::schemas::member_id;
use crate::app::{FollowLeadTraderInput, UseCases};

// The body of `followLeadTrader` (CPY-10..CPY-13).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowLeadTraderInputBody {
    /// The lead portfolio to copy
    portfolio_id: Uuid,
    /// Minor units of USDT moved from the futures wallet into the copy wallet
    #[schema(pattern = "^[0-9]{1,18}$")]
    amount: String,
    mode: CopyModeChoice,
    /// Minor units of USDT per mirrored order, required in `fixed_amount` mode
    #[serde(default)]
    #[schema(nullable = false, pattern = "^[0-9]{1,18}$")]
    fixed_margin: Option<String>,
    /// 1 to 125; 0 or left out follows the lead's leverage
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 125)]
    leverage: Option<i32>,
    /// Take profit on each mirrored position, basis points; 0 is off
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 100_000)]
    take_profit_bps: Option<i32>,
    /// Stop loss on each mirrored position, basis points; 0 is off
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 10_000)]
    stop_loss_bps: Option<i32>,
    /// Max loss stop on the copy wallet, basis points of the amount invested; 0 is off
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 10_000)]
    max_loss_bps: Option<i32>,
    /// The invite code of a private portfolio
    #[serde(default)]
    #[schema(nullable = false)]
    invite_code: Option<String>,
}

#[utoipa::path(
    post,
    path = "/copy/follows",
    operation_id = "followLeadTrader",
    tag = "copytrading",
    summary = "Follow a lead trader with a funded copy wallet",
    security(("memberBearer" = [])),
    request_body = FollowLeadTraderInputBody,
    responses((status = 201, description = "Created", body = CopyWalletBody))
)]
pub(super) async fn follow_lead_trader(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<FollowLeadTraderInputBody>,
) -> HttpResult<(StatusCode, Json<CopyWalletBody>)> {
    let fixed_margin = body
        .fixed_margin
        .as_deref()
        .map(|s| minor("body.fixedMargin", s))
        .transpose()?;
    let out = cases
        .follow_lead_trader(FollowLeadTraderInput {
            copier_id: member_id(&auth)?,
            portfolio_id: body.portfolio_id,
            amount: minor("body.amount", &body.amount)?,
            mode: body.mode.into(),
            fixed_margin,
            leverage: body.leverage.unwrap_or(0),
            take_profit_bps: body.take_profit_bps.unwrap_or(0),
            stop_loss_bps: body.stop_loss_bps.unwrap_or(0),
            max_loss_bps: body.max_loss_bps.unwrap_or(0),
            invite_code: body.invite_code,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(out.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/copy/follows answers its contract and the problem codes"]
    fn follow_lead_trader_http() {}
}
