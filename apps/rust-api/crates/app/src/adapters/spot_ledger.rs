//! `oxb_mod_spot` holds member funds through the ledger (LED-10, LED-11, ENG-583).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_ledger::Ledger;
use oxb_mod_spot::app::{Funds, NewHold};
use uuid::Uuid;

/// The ledger's holds as the spot module's [`Funds`].
pub struct SpotLedger {
    ledger: Ledger,
}

impl SpotLedger {
    /// The ledger on the shared clock: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Ledger::new(deps.clock.clone()),
        }
    }
}

#[async_trait]
impl Funds for SpotLedger {
    async fn hold(&self, tx: &mut Tx<'_>, hold: &NewHold) -> Result<Uuid, AppError> {
        Ok(self.ledger.place_hold(tx, hold).await?.id)
    }

    async fn release(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        idempotency_key: &str,
    ) -> Result<(), AppError> {
        self.ledger
            .release_hold(tx, hold_id, idempotency_key)
            .await
            .map(|_| ())
    }
}
