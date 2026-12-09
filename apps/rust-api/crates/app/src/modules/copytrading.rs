//! Registration of `oxb_mod_copytrading` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_copytrading::CopytradingModule;

use crate::adapters::{
    CopytradingAccounts, CopytradingAudit, CopytradingDesk, CopytradingEligibility,
    CopytradingMirror, CopytradingStats,
};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(CopytradingModule::new(
        deps,
        Arc::new(CopytradingEligibility::new(deps)),
        Arc::new(CopytradingAccounts::new(deps)),
        Arc::new(CopytradingStats::new(deps)),
        Arc::new(CopytradingAudit::new(deps)),
        Arc::new(CopytradingMirror::new(deps)),
        Arc::new(CopytradingDesk::new(deps)),
    ))
}
