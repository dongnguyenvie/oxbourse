//! `oxb_mod_spot`: the spot order gateway and the member's orders and trades (spot.md SPT-3,
//! SPT-8..14, trading-api.md XAP-2, XAP-5): the market filters, the worst-case hold, the commands
//! to the matching shards (`oxb_mod_spot::app::matching_service`) and the projection of their events.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `SpotModule::new` only wires structs: no query, no dial (the offline build of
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
    Assets, Audit, Depth, Engine, Funds, Matching, MmControl, Notify, Signer, UseCases, Wallet,
};
use crate::domain::jobs::{
    SWEEP_PENDING_ORDERS, SWEEP_PENDING_ORDERS_CRON, SWEEP_PENDING_ORDERS_SCHEDULE,
};
use crate::http::compat::Compat;

/// What the module consumes of other modules (ENG-583).
pub struct Providers {
    /// The ledger holds of the gateway (LED-10, LED-11).
    pub funds: Arc<dyn Funds>,
    /// The spot matching shards, over the event log (SPT-14, SPT-23).
    pub matching: Arc<dyn Matching>,
    /// The asset registry, for the markets staff create (XAD-21).
    pub assets: Arc<dyn Assets>,
    /// The audit log of staff actions.
    pub audit: Arc<dyn Audit>,
    /// The public depth of the books (MKD-12, MKD-13).
    pub depth: Arc<dyn Depth>,
    /// Private realtime frames to a member (XAP-20, SPT-29).
    pub notify: Arc<dyn Notify>,
    /// The check of signed compat requests (XAP-7, XAP-30).
    pub signer: Arc<dyn Signer>,
    /// Balances and asset codes for the compat API (XAP-30).
    pub wallet: Arc<dyn Wallet>,
    /// The kill switch of the market-maker bot (XAD-22).
    pub mm: Arc<dyn MmControl>,
}

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "spot";

/// The spot module, built once at boot by `oxb_app::modules::spot`.
pub struct SpotModule {
    cases: Arc<UseCases>,
    compat: Arc<Compat>,
}

impl SpotModule {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps, providers: Providers) -> Self {
        let (signer, wallet, mm) = (providers.signer, providers.wallet, providers.mm);
        let order_signer = signer.clone();
        let cases = Arc::new(
            UseCases::new(
                deps.db.clone(),
                deps.clock.clone(),
                deps.jobs.clone(),
                deps.events.clone(),
                providers.funds,
                providers.notify,
                Engine {
                    matching: providers.matching,
                    depth: providers.depth,
                    shards: deps.config.engine.shards.clone(),
                    max_inflight: deps.config.engine.max_inflight,
                    place_ttl: deps.config.engine.spot_place_ttl,
                },
                deps.guards.clone(),
                providers.assets,
                providers.audit,
            )
            .with_mm_control(mm)
            .with_signer(order_signer),
        );
        Self {
            compat: Arc::new(Compat {
                cases: cases.clone(),
                signer,
                wallet,
            }),
            cases,
        }
    }
}

impl Module for SpotModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    /// The compat API: `/api/v3` and `/ws/<listenKey>` (XAP-30, XAP-31).
    fn extra_router(&self) -> Option<axum::Router> {
        Some(http::compat::router(self.compat.clone()))
    }

    fn jobs(&self, jobs: &mut JobRegistry, _outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                SWEEP_PENDING_ORDERS,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_sweep_pending_orders().await }
                },
            )?;
            jobs.schedule(
                SWEEP_PENDING_ORDERS_SCHEDULE,
                SWEEP_PENDING_ORDERS_CRON,
                SWEEP_PENDING_ORDERS,
                &serde_json::json!({}),
            )?;
        }
        // gen:jobs
        Ok(())
    }

    /// One projector (SPT-13) and one public market-data feed (MKD-13) per spot shard.
    fn background(&self) -> Vec<BackgroundTask> {
        let mut tasks: Vec<BackgroundTask> = self
            .cases
            .projectors()
            .into_iter()
            .map(|p| Box::pin(p.run()) as BackgroundTask)
            .collect();
        tasks.extend(self.cases.feeds());
        tasks
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: router exposes the operations of the module under tag spot"]
    fn router_operations() {}
}
