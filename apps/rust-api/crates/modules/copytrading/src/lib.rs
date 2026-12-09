//! `oxb_mod_copytrading`: lead trader applications, lead portfolios with their profile and
//! settings (copy-trading.md CPY-1, CPY-2, CPY-3): the operations under tag `copytrading`. The
//! applicant requirements are read through the [`app::LeadEligibility`] trait the module declares
//! (ENG-583).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `CopytradingModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_kernel_platform::{BackgroundTask, Deps, Module, ModuleRouter};

use crate::app::{CopyAccounts, LeadDesk, LeadEligibility, MirrorEngine, MirrorVenue, UseCases};

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "copytrading";

/// The copytrading module, built once at boot by `oxb_app::modules::copytrading`.
pub struct CopytradingModule {
    cases: Arc<UseCases>,
    /// The mirroring engine (CPY-20..CPY-28), run as background tasks.
    mirror: Arc<MirrorEngine>,
}

impl CopytradingModule {
    /// Wires the use cases on the shared components.
    pub fn new(
        deps: &Deps,
        eligibility: Arc<dyn LeadEligibility>,
        accounts: Arc<dyn CopyAccounts>,
        venue: Arc<dyn MirrorVenue>,
        desk: Arc<dyn LeadDesk>,
    ) -> Self {
        let cases = Arc::new(UseCases::new(
            deps.db.clone(),
            deps.clock.clone(),
            eligibility,
            accounts,
            desk,
            deps.guards.clone(),
        ));
        let mirror = Arc::new(MirrorEngine::new(
            deps.db.clone(),
            deps.clock.clone(),
            cases.clone(),
            venue,
            deps.config.engine.copy_max_slippage_bps,
        ));
        Self { cases, mirror }
    }
}

impl Module for CopytradingModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    /// The mirroring engine: the fan-out of lead fills and the housekeeping loop; the copier
    /// tasks start from them (CPY-20, CPY-23).
    fn background(&self) -> Vec<BackgroundTask> {
        self.mirror.tasks()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: router exposes the operations of the module under tag copytrading"]
    fn router_operations() {}
}
