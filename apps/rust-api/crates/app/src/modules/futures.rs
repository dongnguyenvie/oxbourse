//! Registration of `oxb_mod_futures` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_futures::{FuturesModule, Providers};
use oxb_mod_marketdata_port::DepthReader;

use oxb_mod_futures::app::{EngineRisk, LogFeeds};

use crate::adapters::{
    FuturesAudit, FuturesBook, FuturesDepth, FuturesLedger, FuturesMatching, FuturesSigner,
};

pub(super) fn module(deps: &Deps, depth: Arc<dyn DepthReader>) -> Box<dyn Module> {
    Box::new(build(deps, depth))
}

/// The futures module on `deps`, as the `api` and the `risk` role build it.
pub(crate) fn build(deps: &Deps, depth: Arc<dyn DepthReader>) -> FuturesModule {
    FuturesModule::new(
        deps,
        Providers {
            funds: Arc::new(FuturesLedger::new(deps)),
            matching: Arc::new(FuturesMatching::new(deps)),
            risk: Arc::new(EngineRisk),
            feeds: Arc::new(LogFeeds::new(&deps.eventlog)),
            audit: Arc::new(FuturesAudit::new(deps)),
            book: Arc::new(FuturesBook::new(deps)),
            signer: Arc::new(FuturesSigner::new(deps)),
            depth: Arc::new(FuturesDepth::new(depth)),
        },
    )
}
