//! `oxb_mod_futures`: the native USDT-M perpetual futures operations and the member's perp orders,
//! trades and isolated positions (futures.md FUT-1..5, FUT-11..17, RSK-10, RSK-11, RSK-32;
//! trading-api.md XAP-2, XAP-5, XAP-20, XAP-21): the market filters and margin admission, the
//! commands to the perp matching shards (`oxb_mod_spot::app::matching_service`, engine `perp`), the projection and
//! settlement of their events into positions and the ledger, leverage and margin changes, and the
//! private `orders`, `trades` and `positions` streams.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `FuturesModule::new` only wires structs: no query, no dial (the offline build of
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
use oxb_mod_realtime_port::{Event, Source};

use crate::app::{Book, Depth, Engine, Feeds, Funds, Matching, Risk, Signer, UseCases};
use crate::domain::jobs::{
    SWEEP_PENDING_ORDERS, SWEEP_PENDING_ORDERS_CRON, SWEEP_PENDING_ORDERS_SCHEDULE,
};
use crate::http::compat::Compat;

/// What the module consumes of other modules, engines and services (ENG-583).
pub struct Providers {
    /// The ledger: holds, entries and free collateral of the futures wallet (LED-10..13).
    pub funds: Arc<dyn Funds>,
    /// The perp matching shards, over the event log (FUT-6, SPT-23).
    pub matching: Arc<dyn Matching>,
    /// The position and margin math of `oxb_engine_risk`.
    pub risk: Arc<dyn Risk>,
    /// The mark and funding logs of the risk service (RSK-8, RSK-32).
    pub feeds: Arc<dyn Feeds>,
    /// The ledger's insurance fund, read-only (XAD-32).
    pub book: Arc<dyn Book>,
    /// The check of signed compat requests (XAP-7, XAP-30).
    pub signer: Arc<dyn Signer>,
    /// The public depth of the perp books (FUT-20).
    pub depth: Arc<dyn Depth>,
}

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "futures";

/// The futures module, built once at boot by `oxb_app::modules::futures`.
pub struct FuturesModule {
    cases: Arc<UseCases>,
    compat: Arc<Compat>,
}

impl FuturesModule {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps, providers: Providers) -> Self {
        let signer = providers.signer;
        let cases = Arc::new(UseCases::new(
            deps.db.clone(),
            deps.clock.clone(),
            providers.funds,
            Engine {
                matching: providers.matching,
                shards: deps.config.engine.shards.clone(),
                max_inflight: deps.config.engine.max_inflight,
                liq_fee_bps: deps.config.engine.liq_fee_bps,
                place_ttl: deps.config.engine.futures_place_ttl,
            },
            providers.risk,
            providers.feeds,
            providers.book,
            providers.depth,
            deps.realtime.clone(),
            deps.guards.clone(),
        ));
        Self {
            compat: Arc::new(Compat {
                cases: cases.clone(),
                signer,
            }),
            cases,
        }
    }
}

impl FuturesModule {
    /// The module's use cases, for an adapter that forwards to them (ENG-583).
    pub fn use_cases(&self) -> Arc<UseCases> {
        Arc::clone(&self.cases)
    }

    /// The `risk` service of the perp markets (RSK-28) on this module's use cases until `stop`
    /// resolves: mark, funding, liquidation and triggers ([`app::run_risk`]); the role that starts
    /// it hands over the perp books of the market-data module (`board`).
    ///
    /// # Errors
    /// A perp market whose symbol or risk spec the engines refuse.
    pub async fn run_risk(
        &self,
        deps: &Deps,
        board: Arc<dyn app::mark_feed::PerpBoard>,
        stop: impl std::future::Future<Output = ()>,
    ) -> Result<(), oxb_kernel_core::AppError> {
        app::run_risk(
            self.cases.clone(),
            deps.eventlog.clone(),
            deps.hub.clone(),
            board,
            app::RiskSettings {
                liq_fee_bps: deps.config.engine.liq_fee_bps,
                liq_partial_bps: deps.config.engine.liq_partial_bps,
            },
            stop,
        )
        .await
    }
}

impl Module for FuturesModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    /// The compat API: `/fapi/v1` and `/fapi/ws/<listenKey>` (XAP-30, XAP-31, XAP-36).
    fn extra_router(&self) -> Option<axum::Router> {
        Some(http::compat::router(self.compat.clone()))
    }

    /// `futures.sweep-pending-orders`, every minute (FUT-12).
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

    /// One projector per perp shard (FUT-13).
    fn background(&self) -> Vec<BackgroundTask> {
        self.cases
            .projectors()
            .into_iter()
            .map(|p| Box::pin(p.run()) as BackgroundTask)
            .collect()
    }
}

/// The private stream events the module pushes (XAP-20, FUT-17), for the realtime catalog.
pub struct FuturesEvents;

impl Source for FuturesEvents {
    fn realtime_events(&self) -> Vec<Event> {
        http::streams::events()
    }
}

// The operations and their tags are checked in `crates/app/tests/module_router_tags.rs`
// (OXB-15.37, ENG-585).
