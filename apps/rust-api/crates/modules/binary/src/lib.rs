//! `oxb_mod_binary`: binary options: symbols, UTC-aligned rounds and Up/Down orders (BIN-1..BIN-16).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `BinaryModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_infra_queue::HandlerOptions;
use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};

pub use crate::app::IndexTicks;
use crate::app::UseCases;
use crate::domain::jobs::{ADVANCE_ROUNDS, ADVANCE_ROUNDS_CRON, ADVANCE_ROUNDS_SCHEDULE};
pub use crate::domain::rounds::IndexTick;
use crate::infra::PgRoundRepository;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "binary";

/// The binary module, built once at boot by `oxb_app::modules::binary`.
pub struct BinaryModule {
    cases: Arc<UseCases>,
}

impl BinaryModule {
    /// Wires the use cases on the shared components and `index`, the index ticks of market data
    /// (an adapter of `oxb_app`, ENG-583).
    pub fn new(deps: &Deps, index: Arc<dyn IndexTicks>) -> Self {
        Self {
            cases: Arc::new(UseCases::new(
                deps.db.clone(),
                deps.clock.clone(),
                deps.jobs.clone(),
                deps.events.clone(),
                Arc::new(PgRoundRepository),
                index,
            )),
        }
    }
}

impl Module for BinaryModule {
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
                ADVANCE_ROUNDS,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_advance_rounds().await }
                },
            )?;
            jobs.schedule(
                ADVANCE_ROUNDS_SCHEDULE,
                ADVANCE_ROUNDS_CRON,
                ADVANCE_ROUNDS,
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
    #[ignore = "test ticket: router exposes the operations of the module under tag binary"]
    fn router_operations() {}
}
