//! Registration of `oxb_mod_wallet` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_wallet::{Providers, WalletModule};

use crate::adapters::{WalletAssets, WalletFaucet, WalletLedger, WalletLedgerTrades, WalletUsers};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(WalletModule::new(
        deps,
        Providers {
            assets: Arc::new(WalletAssets::new(deps)),
            funds: Arc::new(WalletLedger::new(deps)),
            members: Arc::new(WalletUsers::new(deps)),
            trades: Arc::new(WalletLedgerTrades::new(deps)),
            faucet: Arc::new(WalletFaucet::new(deps)),
        },
    ))
}
