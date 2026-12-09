//! Registration of `oxb_mod_spot` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_marketdata_port::DepthReader;
use oxb_mod_spot::{Providers, SpotModule};

use crate::adapters::{
    SpotAssets, SpotAudit, SpotDepth, SpotLedger, SpotMatching, SpotMmControl, SpotNotify,
    SpotSigner, SpotWallet,
};

pub(super) fn module(deps: &Deps, depth: Arc<dyn DepthReader>) -> Box<dyn Module> {
    Box::new(SpotModule::new(
        deps,
        Providers {
            funds: Arc::new(SpotLedger::new(deps)),
            matching: Arc::new(SpotMatching::new(deps)),
            notify: Arc::new(SpotNotify::new(deps)),
            assets: Arc::new(SpotAssets::new(deps)),
            audit: Arc::new(SpotAudit::new(deps)),
            depth: Arc::new(SpotDepth::new(depth)),
            signer: Arc::new(SpotSigner::new(deps)),
            wallet: Arc::new(SpotWallet::new(deps)),
            mm: Arc::new(SpotMmControl::new(&deps.config)),
        },
    ))
}
