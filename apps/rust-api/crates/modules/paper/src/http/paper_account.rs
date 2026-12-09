//! `paperAccount`: `GET /v1/paper/account` (PAP-1), plus the account shape the faucet operations
//! return too.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use oxb_mod_ledger_port::{Uuid, WalletType};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::{PaperAccount, PaperWallet, UseCases};

/// One wallet of the paper book; amounts are minor units as strings.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaperWalletBody {
    /// `funding`, `spot`, `futures` or `binary`.
    wallet_type: String,
    available: String,
    locked: String,
}

impl From<PaperWallet> for PaperWalletBody {
    fn from(w: PaperWallet) -> Self {
        let wallet_type = match w.wallet {
            WalletType::Spot => "spot",
            WalletType::Futures => "futures",
            WalletType::Binary => "binary",
            WalletType::Funding => "funding",
        };
        Self {
            wallet_type: wallet_type.to_owned(),
            available: w.available.minor().to_string(),
            locked: w.locked.minor().to_string(),
        }
    }
}

/// The response of `paperAccount`, `claimPaperFunds` and `resetPaperAccount`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaperAccountOutputBody {
    /// The asset code of the paper book (`USDT`).
    asset: String,
    /// Decimals of the minor unit.
    scale: i16,
    /// What one claim credits, in minor units.
    faucet_amount: String,
    wallets: Vec<PaperWalletBody>,
    /// When the next claim is allowed; null when one is allowed now.
    #[schema(required = true)]
    next_claim_at: Option<DateTime<Utc>>,
}

impl From<PaperAccount> for PaperAccountOutputBody {
    fn from(a: PaperAccount) -> Self {
        Self {
            asset: a.asset,
            scale: a.scale,
            faucet_amount: a.faucet_amount.minor().to_string(),
            wallets: a.wallets.into_iter().map(Into::into).collect(),
            next_claim_at: a.next_claim_at,
        }
    }
}

/// The member id of a request.
pub(super) fn member_id(user_id: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(user_id).map_err(AppError::internal)
}

#[utoipa::path(
    get,
    path = "/paper/account",
    operation_id = "paperAccount",
    tag = "paper",
    summary = "Paper account: balances, faucet amount and next claim",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = PaperAccountOutputBody))
)]
pub(super) async fn paper_account(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
) -> HttpResult<Json<PaperAccountOutputBody>> {
    let out = cases.paper_account(member_id(&m.user_id)?).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/paper/account answers its contract and the problem codes"]
    fn paper_account_http() {}
}
