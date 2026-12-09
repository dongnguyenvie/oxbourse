//! `faucetStatus` (FCT-5): the public flags the web reads before it shows the top-up.

use oxb_kernel_core::AppError;
use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::UseCases;

/// One asset the faucet issues, with its caps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusAsset {
    pub asset: String,
    pub asset_id: Uuid,
    pub per_request_max: Amount,
    pub daily_max: Amount,
}

/// What `faucetStatus` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaucetStatus {
    pub enabled: bool,
    pub paused: bool,
    /// Empty when the faucet is off.
    pub assets: Vec<StatusAsset>,
}

impl UseCases {
    /// The flag, the pause switch and, when on, the assets of `FAUCET_LIMITS` enabled in the
    /// registry with their caps, ordered by code (FCT-5).
    pub async fn faucet_status(&self) -> Result<FaucetStatus, AppError> {
        let paused = self.repo.settings(self.db.conn()).await?.paused;
        let mut assets = Vec::new();
        if self.settings.enabled {
            let codes: Vec<String> = self
                .settings
                .limits
                .iter()
                .map(|(c, _)| c.clone())
                .collect();
            for a in self.repo.assets(self.db.conn(), &codes).await? {
                if let (true, Some(caps)) = (a.enabled, self.settings.caps(&a.code)) {
                    assets.push(StatusAsset {
                        asset: a.code,
                        asset_id: a.id,
                        per_request_max: caps.per_request,
                        daily_max: caps.per_day,
                    });
                }
            }
            assets.sort_by(|a, b| a.asset.cmp(&b.asset));
        }
        Ok(FaucetStatus {
            enabled: self.settings.enabled,
            paused,
            assets,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: faucetStatus lists enabled capped assets only when the flag is on"]
    fn faucet_status_rules() {}
}
