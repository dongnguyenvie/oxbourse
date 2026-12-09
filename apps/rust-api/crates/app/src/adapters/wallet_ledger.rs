//! `oxb_mod_wallet` holds withdrawal funds through the ledger (LED-10, LED-11, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_ledger::Ledger;
use oxb_mod_wallet::Funds;
use oxb_mod_wallet::ledger_port::{NewHold, Uuid};

/// The ledger's [`Ledger`] as the wallet module's [`Funds`].
pub struct WalletLedger {
    ledger: Arc<Ledger>,
}

impl WalletLedger {
    /// The ledger service on the shared clock: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Arc::new(Ledger::new(deps.clock.clone())),
        }
    }
}

#[async_trait]
impl Funds for WalletLedger {
    async fn place_hold(&self, tx: &mut Tx<'_>, hold: &NewHold) -> Result<Uuid, AppError> {
        Ok(self.ledger.place_hold(tx, hold).await?.id)
    }

    async fn release_hold(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        idempotency_key: &str,
    ) -> Result<(), AppError> {
        self.ledger
            .release_hold(tx, hold_id, idempotency_key)
            .await?
            .map(|_| ())
            .ok_or_else(|| AppError::internal("withdrawal hold not found"))
    }
}
