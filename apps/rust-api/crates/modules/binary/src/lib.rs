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

use crate::app::UseCases;
pub use crate::app::{BinaryLedger, IndexTicks, Payout, StakeEntry};
use crate::domain::jobs::{ADVANCE_ROUNDS, ADVANCE_ROUNDS_CRON, ADVANCE_ROUNDS_SCHEDULE};
pub use crate::domain::orders::{ASSET_CODE, POOL_ACCOUNT};
pub use crate::domain::rounds::IndexTick;
use crate::infra::{
    PgAdminRepository, PgOrderRepository, PgRoundRepository, PgSettlementRepository,
    PgViewRepository,
};

/// The ledger DTOs of the `BinaryLedger` trait, for the adapter that implements it.
pub use oxb_mod_ledger_port as ledger_port;

/// Reads whether settlement decided one of a member's real-book stakes (WAL-26), for the wallet's
/// `UNTRADED_DEPOSIT` flag.
pub struct SettledStakes {
    db: oxb_kernel_db::Db,
}

impl SettledStakes {
    /// Wires the reader: no query.
    #[must_use]
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
        }
    }

    /// Whether the member has a real-book order placed at or after `since` that settled `won`,
    /// `lost` or `tie` (a `void` round refunds and is not a trade; the paper book never counts).
    ///
    /// # Errors
    /// A database error.
    pub async fn since(
        &self,
        member_id: uuid::Uuid,
        since: chrono::DateTime<chrono::Utc>,
    ) -> Result<bool, oxb_kernel_core::AppError> {
        use crate::app::ViewRepository as _;
        Ok(PgViewRepository
            .settled_real_stake_since(self.db.conn(), member_id, since)
            .await?)
    }
}

/// Reads whether a member holds an open paper-book stake (PAP-6), for the paper reset; `oxb_app`
/// forwards the paper module's `PaperStakes` here, so `binary_orders` is read only by this module
/// (ENG-567).
pub struct OpenPaperStakes;

impl OpenPaperStakes {
    /// Whether `member_id` has an `open` paper order, on the caller's transaction.
    ///
    /// # Errors
    /// A database error.
    pub async fn any(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        member_id: uuid::Uuid,
    ) -> Result<bool, oxb_kernel_core::AppError> {
        use crate::app::ViewRepository as _;
        Ok(PgViewRepository
            .open_paper_stake(tx.conn(), member_id)
            .await?)
    }
}

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "binary";

/// The binary module, built once at boot by `oxb_app::modules::binary`.
pub struct BinaryModule {
    cases: Arc<UseCases>,
}

impl BinaryModule {
    /// Wires the use cases on the shared components, `index`, the index ticks of market data,
    /// and `ledger`, the ledger orders and settlement post to (adapters of `oxb_app`, ENG-583).
    pub fn new(deps: &Deps, index: Arc<dyn IndexTicks>, ledger: Arc<dyn BinaryLedger>) -> Self {
        Self {
            cases: Arc::new(UseCases::new(
                deps.db.clone(),
                deps.clock.clone(),
                deps.jobs.clone(),
                deps.events.clone(),
                deps.guards.clone(),
                Arc::new(PgRoundRepository),
                Arc::new(PgOrderRepository),
                ledger,
                index,
                Arc::new(PgSettlementRepository),
                Arc::new(PgViewRepository),
                deps.realtime.clone(),
                deps.hub.clone(),
                Arc::new(PgAdminRepository),
                deps.audit.clone(),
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

// Tested in `crates/app/tests/binary_http.rs` (`router_operations`).
