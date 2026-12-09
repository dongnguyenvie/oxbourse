//! Registration of `oxb_mod_wallet` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_wallet::{Providers, WalletModule};

use crate::adapters::{NoDepositRisk, WalletAdmin, WalletAuth, WalletLedger, WalletUsers};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(WalletModule::new(
        deps,
        Providers {
            funds: Arc::new(WalletLedger::new(deps)),
            step_up: Arc::new(WalletAuth::new(deps)),
            members: Arc::new(WalletUsers::new(deps)),
            deposit_risk: Arc::new(NoDepositRisk),
            staff: Arc::new(WalletAdmin),
        },
    ))
}
