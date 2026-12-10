//! `oxb_mod_spot` reads balances and asset codes through the ledger and the assets registry for
//! the compat API (XAP-30, ENG-583): the ledger's cached balances of each asset's spot wallet
//! (`Ledger::balances_of`), never the ledger's `infra` (ENG-567).

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{AccountKey, Book, Owner, SubBalance, WalletType};
use oxb_mod_spot::app::{Wallet, WalletBalance};
use rust_decimal::Decimal;
use uuid::Uuid;

/// The spot wallet of the real book as the spot module's [`Wallet`].
pub struct SpotWallet {
    db: Db,
    ledger: Ledger,
    assets: Arc<AssetsReader>,
}

impl SpotWallet {
    /// The readers on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
            ledger: Ledger::new(deps.clock.clone()),
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }
}

/// Minor units as whole units.
fn units(minor: i128, scale: i16) -> Result<String, AppError> {
    let scale = u32::try_from(scale).map_err(|_| AppError::internal("asset scale below zero"))?;
    Decimal::try_from_i128_with_scale(minor, scale)
        .map(|d| d.normalize().to_string())
        .map_err(|e| AppError::internal(format!("spot balance: {e}")))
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
        let mut assets: Vec<(Uuid, String, i16)> = self
            .assets
            .list()
            .await?
            .into_iter()
            .filter_map(|a| Uuid::parse_str(&a.id).ok().map(|id| (id, a.code, a.scale)))
            .collect();
        // by asset id, the order of the ledger's balance groups
        assets.sort_unstable_by_key(|(id, ..)| *id);
        let key = |asset_id: Uuid, sub_balance| AccountKey {
            owner: Owner::Member(member),
            asset_id,
            book: Book::Real,
            wallet_type: WalletType::Spot,
            sub_balance,
        };
        // per asset: its available, then its locked
        let keys: Vec<AccountKey> = assets
            .iter()
            .flat_map(|(id, ..)| {
                [
                    key(*id, SubBalance::Available),
                    key(*id, SubBalance::Locked),
                ]
            })
            .collect();
        let balances = self.ledger.balances_of(self.db.conn(), &keys).await?;
        let mut out = Vec::new();
        for ((_, code, scale), [free, locked]) in assets.iter().zip(balances.as_chunks::<2>().0) {
            if *free == 0 && *locked == 0 {
                continue;
            }
            out.push(WalletBalance {
                asset: code.clone(),
                free: units(*free, *scale)?,
                locked: units(*locked, *scale)?,
            });
        }
        Ok(out)
    }
}
