//! `getFaucetAllowance` (FCT-6): what the member may still top up today.

use oxb_kernel_core::{AppError, day_start};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::{UseCases, principal_uuid};

/// What is left of one asset's daily cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowanceAsset {
    pub asset: String,
    pub asset_id: Uuid,
    pub left_today: Amount,
}

impl UseCases {
    /// For each asset of `faucetStatus`: its daily cap less the member's own top-ups since
    /// 00:00 UTC (FCT-6, FCT-10); empty when the faucet is off.
    pub async fn get_faucet_allowance(
        &self,
        user_id: &str,
    ) -> Result<Vec<AllowanceAsset>, AppError> {
        let member = principal_uuid(user_id)?;
        let since = day_start(self.clock.now());
        let mut out = Vec::new();
        for a in self.faucet_status().await?.assets {
            let Some(caps) = self.settings.caps(&a.asset) else {
                continue;
            };
            let used = self
                .repo
                .member_issued_since(self.db.conn(), member, a.asset_id, since)
                .await?;
            out.push(AllowanceAsset {
                asset: a.asset,
                asset_id: a.asset_id,
                left_today: caps.left_today(used),
            });
        }
        Ok(out)
    }
}

// Tested in `crates/app/tests/faucet_ops_http.rs` (OXB-15.50, ENG-442, ENG-444).
