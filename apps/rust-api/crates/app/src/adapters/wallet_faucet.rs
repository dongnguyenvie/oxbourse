//! `oxb_mod_wallet` asks the faucet whether this deploy ever issued faucet money, which stops
//! every withdrawal for good (FCT-12, ENG-583), and the boot warning that says so.

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_faucet::IssuedGrants;
use oxb_mod_wallet::Faucet;

/// The faucet's [`IssuedGrants`] as the wallet module's [`Faucet`].
pub struct WalletFaucet(IssuedGrants);

impl WalletFaucet {
    /// Wires the faucet reader: no query.
    pub fn new(deps: &Deps) -> Self {
        Self(IssuedGrants::new(deps))
    }
}

#[async_trait]
impl Faucet for WalletFaucet {
    async fn has_issued(&self) -> Result<bool, AppError> {
        self.0.any().await
    }
}

/// Warns at boot when `DEMO_FAUCET_ENABLED` is off but faucet grants exist: the operator may
/// expect withdrawals to work again, and they never do on this database (FCT-12).
pub(crate) async fn warn_withdrawals_stay_off(deps: &Deps) {
    if deps.config.faucet.enabled {
        return;
    }
    match IssuedGrants::new(deps).any().await {
        Ok(true) => tracing::warn!(
            "DEMO_FAUCET_ENABLED is off but this database has faucet grants: every withdrawal \
             stays refused (WITHDRAWALS_DISABLED_DEMO); real withdrawals need a fresh database"
        ),
        Ok(false) => {}
        Err(e) => tracing::warn!(error = %e, "could not read the faucet grants"),
    }
}
