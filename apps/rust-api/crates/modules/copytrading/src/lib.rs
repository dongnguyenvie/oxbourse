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

use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};

use crate::app::{CopyAccounts, LeadEligibility, UseCases};
use crate::domain::jobs::{
    SETTLE_PROFIT_SHARES, SETTLE_PROFIT_SHARES_CRON, SETTLE_PROFIT_SHARES_SCHEDULE,
};
use oxb_infra_queue::HandlerOptions;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "copytrading";

/// The copytrading module, built once at boot by `oxb_app::modules::copytrading`.
pub struct CopytradingModule {
    cases: Arc<UseCases>,
}

impl CopytradingModule {
    /// Wires the use cases on the shared components.
    pub fn new(
        deps: &Deps,
        eligibility: Arc<dyn LeadEligibility>,
        accounts: Arc<dyn CopyAccounts>,
    ) -> Self {
        Self {
            cases: Arc::new(UseCases::new(
                deps.db.clone(),
                deps.clock.clone(),
                eligibility,
                accounts,
                deps.guards.clone(),
            )),
        }
    }
}

impl Module for CopytradingModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    fn jobs(&self, jobs: &mut JobRegistry, _outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                SETTLE_PROFIT_SHARES,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_settle_profit_shares().await }
                },
            )?;
            // CPY-31: daily at 00:00 UTC.
            jobs.schedule(
                SETTLE_PROFIT_SHARES_SCHEDULE,
                SETTLE_PROFIT_SHARES_CRON,
                SETTLE_PROFIT_SHARES,
                &serde_json::json!({}),
            )?;
        }
        // gen:jobs
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: router exposes the operations of the module under tag copytrading"]
    fn router_operations() {}
}
