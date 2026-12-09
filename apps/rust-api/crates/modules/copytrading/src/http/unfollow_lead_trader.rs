//! `unfollowLeadTrader`: `POST /v1/copy/follows/{portfolioId}/unfollow`.

use std::sync::Arc;

use axum::extract::{Path, State};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::copy_wallet_schemas::CopyWalletBody;
use super::schemas::member_id;
use crate::app::{UnfollowLeadTraderInput, UseCases};

// The body of `unfollowLeadTrader` (CPY-14).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnfollowLeadTraderInputBody {
    /// True: close every copy position at market. False: keep them open as my own.
    close_positions: bool,
}

#[utoipa::path(
    post,
    path = "/copy/follows/{portfolioId}/unfollow",
    operation_id = "unfollowLeadTrader",
    tag = "copytrading",
    summary = "Stop copying a lead trader",
    security(("memberBearer" = [])),
    params(("portfolioId" = Uuid, Path, description = "The lead portfolio")),
    request_body = UnfollowLeadTraderInputBody,
    responses((status = 200, description = "OK", body = CopyWalletBody))
)]
pub(super) async fn unfollow_lead_trader(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(portfolio_id): Path<Uuid>,
    Json(body): Json<UnfollowLeadTraderInputBody>,
) -> HttpResult<Json<CopyWalletBody>> {
    let out = cases
        .unfollow_lead_trader(UnfollowLeadTraderInput {
            copier_id: member_id(&auth)?,
            portfolio_id,
            close_positions: body.close_positions,
        })
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/copy/follows/{portfolioId}/unfollow answers its contract and the problem codes"]
    fn unfollow_lead_trader_http() {}
}
