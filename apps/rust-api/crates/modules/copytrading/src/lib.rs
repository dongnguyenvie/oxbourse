//! `oxb_mod_copytrading`: lead trader applications, lead portfolios with their profile and
//! settings (copy-trading.md CPY-1, CPY-2, CPY-3): the operations under tag `copytrading`. The
//! applicant requirements are read through the [`app::LeadEligibility`] trait the module declares
//! (ENG-583). The stats job (CPY-8) recomputes the public stats every 5 minutes from
//! [`app::StatsSource`], and `listLeaderboard` / `getLeadTrader` serve them (CPY-42, CPY-43).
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

use oxb_infra_queue::HandlerOptions;
use oxb_kernel_platform::{
    BackgroundTask, Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError,
};

use crate::app::{
    Audit, CopyAccounts, LeadDesk, LeadEligibility, MirrorEngine, MirrorVenue, StatsSource,
    UseCases,
};
use crate::domain::jobs::{
    COMPUTE_STATS, COMPUTE_STATS_CRON, COMPUTE_STATS_SCHEDULE, SETTLE_PROFIT_SHARES,
    SETTLE_PROFIT_SHARES_CRON, SETTLE_PROFIT_SHARES_SCHEDULE,
};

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
    #[allow(
        clippy::too_many_arguments,
        reason = "a constructor takes each shared component and port by name"
    )]
    pub fn new(
        deps: &Deps,
        eligibility: Arc<dyn LeadEligibility>,
        accounts: Arc<dyn CopyAccounts>,
        stats: Arc<dyn StatsSource>,
        audit: Arc<dyn Audit>,
        venue: Arc<dyn MirrorVenue>,
        desk: Arc<dyn LeadDesk>,
    ) -> Self {
        let cases = Arc::new(UseCases::new(
            deps.db.clone(),
            deps.clock.clone(),
            eligibility,
            accounts,
            desk,
            stats,
            deps.guards.clone(),
            audit,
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
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                COMPUTE_STATS,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_compute_stats().await }
                },
            )?;
            jobs.schedule(
                COMPUTE_STATS_SCHEDULE,
                COMPUTE_STATS_CRON,
                COMPUTE_STATS,
                &serde_json::json!({}),
            )?;
        }
        // gen:jobs
        Ok(())
    }
}

// The router is exercised operation by operation through the real app in `crates/app/tests/copytrading_http.rs` and
// `crates/app/tests/copytrading_flows.rs` (OXB-9.11); `pnpm --filter rust-api check:schema-names` checks the tags.
