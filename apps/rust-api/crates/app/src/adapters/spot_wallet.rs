//! `oxb_mod_spot` reads balances and asset codes through the ledger and the assets registry for
//! the compat API (XAP-30, ENG-583).

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_ledger::infra::history::{self, BalanceFilter};
use oxb_mod_spot::app::{Wallet, WalletBalance};
use rust_decimal::Decimal;
use uuid::Uuid;

/// The spot wallet of the real book as the spot module's [`Wallet`].
pub struct SpotWallet {
    db: Db,
    assets: Arc<AssetsReader>,
}

impl SpotWallet {
    /// The readers on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }
}

/// Minor units as whole units.
fn units(minor: &str, scale: i16) -> String {
    let scale = u32::try_from(scale).unwrap_or(0);
    minor
        .parse::<i128>()
        .ok()
        .and_then(|m| Decimal::try_from_i128_with_scale(m, scale).ok())
        .map_or_else(|| "0".to_owned(), |d| d.normalize().to_string())
}

#[async_trait]
impl Wallet for SpotWallet {
    async fn asset_codes(&self) -> Result<BTreeMap<Uuid, String>, AppError> {
        Ok(self
            .assets
            .list()
            .await?
            .into_iter()
            .filter_map(|a| Uuid::parse_str(&a.id).ok().map(|id| (id, a.code)))
            .collect())
    }

    async fn balances(&self, member: Uuid) -> Result<Vec<WalletBalance>, AppError> {
        let assets = self.assets.list().await?;
        let groups = history::balance_groups(
            self.db.conn(),
            member,
            &BalanceFilter {
                book: "real",
                wallet_type: Some("spot"),
                asset_id: None,
            },
            None,
            1000,
        )
        .await?;
        Ok(groups
            .into_iter()
            .filter_map(|g| {
                let asset = assets.iter().find(|a| a.id == g.asset_id.to_string())?;
                let (free, locked) = (
                    units(&g.available, asset.scale),
                    units(&g.locked, asset.scale),
                );
                (free != "0" || locked != "0").then(|| WalletBalance {
                    asset: asset.code.clone(),
                    free,
                    locked,
                })
            })
            .collect())
    }
}
