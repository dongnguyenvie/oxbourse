//! `adminGetFaucetStats` (FCT-21): issued totals per asset and the pause switch.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::UseCases;
use crate::domain::Settings;

/// The totals of one asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsAsset {
    pub asset: String,
    pub asset_id: Uuid,
    /// Member + staff.
    pub issued: Amount,
    pub member_issued: Amount,
    pub staff_issued: Amount,
    pub grants: i64,
    /// `None` for an asset not in `FAUCET_LIMITS`.
    pub per_request_max: Option<Amount>,
    pub daily_max: Option<Amount>,
}

/// What `adminGetFaucetStats` (and `adminSetFaucetPaused`) return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminGetFaucetStats {
    pub enabled: bool,
    pub paused: bool,
    /// Who paused, while paused.
    pub paused_by: Option<Uuid>,
    pub paused_at: Option<DateTime<Utc>>,
    pub assets: Vec<StatsAsset>,
}

impl UseCases {
    /// One item per asset with grants or a cap, ordered by code (FCT-21).
    pub async fn admin_get_faucet_stats(&self) -> Result<AdminGetFaucetStats, AppError> {
        let settings = self.repo.settings(self.db.conn()).await?;
        self.stats_with(settings).await
    }

    pub(super) async fn stats_with(
        &self,
        settings: Settings,
    ) -> Result<AdminGetFaucetStats, AppError> {
        let mut by_code: BTreeMap<String, StatsAsset> = BTreeMap::new();
        for s in self.repo.stats(self.db.conn()).await? {
            let issued = s
                .member_issued
                .checked_add(s.staff_issued)
                .map_err(|_| AppError::internal("faucet total out of range"))?;
            let caps = self.settings.caps(&s.asset_code);
            by_code.insert(
                s.asset_code.clone(),
                StatsAsset {
                    asset: s.asset_code,
                    asset_id: s.asset_id,
                    issued,
                    member_issued: s.member_issued,
                    staff_issued: s.staff_issued,
                    grants: s.grants,
                    per_request_max: caps.map(|c| c.per_request),
                    daily_max: caps.map(|c| c.per_day),
                },
            );
        }
        let codes: Vec<String> = self
            .settings
            .limits
            .iter()
            .map(|(c, _)| c.clone())
            .collect();
        for a in self.repo.assets(self.db.conn(), &codes).await? {
            if by_code.contains_key(&a.code) {
                continue;
            }
            let Some(caps) = self.settings.caps(&a.code) else {
                continue;
            };
            let zero = Amount::from_minor(0);
            by_code.insert(
                a.code.clone(),
                StatsAsset {
                    asset: a.code,
                    asset_id: a.id,
                    issued: zero,
                    member_issued: zero,
                    staff_issued: zero,
                    grants: 0,
                    per_request_max: Some(caps.per_request),
                    daily_max: Some(caps.per_day),
                },
            );
        }
        Ok(AdminGetFaucetStats {
            enabled: self.settings.enabled,
            paused: settings.paused,
            paused_by: settings.updated_by.filter(|_| settings.paused),
            paused_at: settings.updated_at.filter(|_| settings.paused),
            assets: by_code.into_values().collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminGetFaucetStats totals per asset, caps, paused by"]
    fn admin_get_faucet_stats_rules() {}
}
