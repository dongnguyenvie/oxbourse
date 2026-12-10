//! `oxb_mod_ledger`: the double-entry ledger (ledger.md, LED-1..11, LED-21): accounts, entries,
//! postings, cached balances and holds. Other modules move money only through [`Ledger`].
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `LedgerModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};

pub use crate::app::{Accounts, Ledger, NewTransfer};
use crate::app::{Audit, LockSource, UseCases};
use crate::domain::jobs::{
    PARTITION_MAINTENANCE, PARTITION_MAINTENANCE_CRON, PARTITION_MAINTENANCE_SCHEDULE, RECONCILE,
    RECONCILE_CRON, RECONCILE_SCHEDULE, ReconcilePayload,
};
use oxb_infra_queue::HandlerOptions;
/// The port's types, for the engine decoders `oxb_app` wires (LED-22).
pub use oxb_mod_ledger_port as port;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "ledger";

/// The ledger module, built once at boot by `oxb_app::modules::ledger`.
pub struct LedgerModule {
    cases: Arc<UseCases>,
    ledger: Arc<Ledger>,
}

impl LedgerModule {
    /// Wires the use cases on the shared components; `audit` records the staff actions (the
    /// adapter of the admin module's `AuditProvider`). Its reconciliation knows no lock source
    /// but holds; the module the API runs is built by [`Self::with_lock_sources`].
    pub fn new(deps: &Deps, audit: Arc<dyn Audit>) -> Self {
        Self::with_lock_sources(deps, audit, Vec::new())
    }

    /// [`Self::new`] whose reconciliation counts `locks` next to holds (LED-10, LED-53).
    pub fn with_lock_sources(
        deps: &Deps,
        audit: Arc<dyn Audit>,
        locks: Vec<Arc<dyn LockSource>>,
    ) -> Self {
        let ledger = Arc::new(Ledger::new(deps.clock.clone()));
        Self {
            cases: Arc::new(
                UseCases::new(
                    deps.db.clone(),
                    deps.clock.clone(),
                    deps.jobs.clone(),
                    deps.events.clone(),
                    ledger.clone(),
                    deps.guards.clone(),
                    audit,
                )
                .with_lock_sources(locks),
            ),
            ledger,
        }
    }

    /// The ledger service other modules reach through their adapters (ENG-583).
    pub fn ledger(&self) -> Arc<Ledger> {
        self.ledger.clone()
    }
}

impl Module for LedgerModule {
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
                RECONCILE,
                HandlerOptions::default(),
                move |payload: ReconcilePayload, _job| {
                    let cases = cases.clone();
                    async move { cases.run_reconcile(payload).await }
                },
            )?;
            // LED-50: hourly; a staff request queues the same job with its run id.
            jobs.schedule(
                RECONCILE_SCHEDULE,
                RECONCILE_CRON,
                RECONCILE,
                &ReconcilePayload::default(),
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                PARTITION_MAINTENANCE,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_partition_maintenance().await }
                },
            )?;
            jobs.schedule(
                PARTITION_MAINTENANCE_SCHEDULE,
                PARTITION_MAINTENANCE_CRON,
                PARTITION_MAINTENANCE,
                &serde_json::json!({}),
            )?;
        }
        // gen:jobs
        Ok(())
    }
}
