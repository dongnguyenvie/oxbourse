//! `oxb_mod_wallet` asks the ledger whether a member traded an asset since a deposit, for the
//! `UNTRADED_DEPOSIT` risk flag (WAL-26, ENG-583); a settled real-book binary stake of the binary
//! quote asset counts as a trade too.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_binary::{ASSET_CODE, SettledStakes};
use oxb_mod_ledger::Accounts;
use oxb_mod_wallet::Trades;
use oxb_mod_wallet::ledger_port::{AccountReader, Uuid};

/// The ledger's [`AccountReader`] as the wallet module's [`Trades`].
pub struct WalletLedgerTrades {
    ledger: Arc<dyn AccountReader>,
    binary: SettledStakes,
    assets: super::LedgerAssets,
}

impl WalletLedgerTrades {
    /// Wires the ledger reader: no query.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Arc::new(Accounts::new(deps.db.clone())),
            binary: SettledStakes::new(deps),
            assets: super::LedgerAssets::new(deps),
        }
    }
}

#[async_trait]
impl Trades for WalletLedgerTrades {
    async fn traded_since(
        &self,
        user_id: Uuid,
        asset_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<bool, AppError> {
        if self.ledger.traded_since(user_id, asset_id, since).await? {
            return Ok(true);
        }
        let is_binary_asset = self
            .assets
            .any(ASSET_CODE)
            .await?
            .is_some_and(|(asset, _)| asset.id == asset_id);
        if !is_binary_asset {
            return Ok(false);
        }
        self.binary.since(user_id, since).await
    }
}
