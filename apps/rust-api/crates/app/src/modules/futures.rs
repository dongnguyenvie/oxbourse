//! Registration of `oxb_mod_futures` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_futures::{FuturesModule, Providers};
use oxb_mod_marketdata_port::DepthReader;

use crate::adapters::{
    FuturesAudit, FuturesBook, FuturesDepth, FuturesFeeds, FuturesLedger, FuturesMatching,
    FuturesRisk, FuturesSigner,
};

pub(super) fn module(deps: &Deps, depth: Arc<dyn DepthReader>) -> Box<dyn Module> {
    Box::new(FuturesModule::new(
        deps,
        Providers {
            funds: Arc::new(FuturesLedger::new(deps)),
            matching: Arc::new(FuturesMatching::new(deps)),
            risk: Arc::new(FuturesRisk),
            feeds: Arc::new(FuturesFeeds::new(deps)),
            audit: Arc::new(FuturesAudit::new(deps)),
            book: Arc::new(FuturesBook::new(deps)),
            signer: Arc::new(FuturesSigner::new(deps)),
            depth: Arc::new(FuturesDepth::new(depth)),
        },
    ))
}
