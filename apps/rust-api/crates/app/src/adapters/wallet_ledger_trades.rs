//! `oxb_mod_wallet` asks the ledger whether a member traded an asset since a deposit, for the
//! `UNTRADED_DEPOSIT` risk flag (WAL-26, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_ledger::Accounts;
use oxb_mod_wallet::Trades;
use oxb_mod_wallet::ledger_port::{AccountReader, Uuid};

/// The ledger's [`AccountReader`] as the wallet module's [`Trades`].
pub struct WalletLedgerTrades {
    ledger: Arc<dyn AccountReader>,
}

impl WalletLedgerTrades {
    /// Wires the ledger reader: no query.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Arc::new(Accounts::new(deps.db.clone())),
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
        self.ledger.traded_since(user_id, asset_id, since).await
    }
}
