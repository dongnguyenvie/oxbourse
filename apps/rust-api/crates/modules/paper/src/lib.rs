//! `oxb_mod_paper`: the paper book faucet and reset (paper.md, PAP-1, PAP-5, PAP-6): a member claims
//! 10 000 paper USDT once per 24 h and can reset the book to that amount.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `PaperModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

/// The ledger DTOs of the `PaperLedger` trait, for the adapter that implements it.
pub use oxb_mod_ledger_port as ledger_port;

pub use crate::app::mm_bot::{self, MmConfig, MmIndex, MmOrders};
pub use crate::app::{PaperEntry, PaperLedger, PaperStakes};
pub use crate::domain::{ASSET_CODE, FAUCET_ACCOUNT, Move};

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module, ModuleRouter};

use crate::app::UseCases;
use crate::infra::PgPaperRepository;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "paper";

/// The paper module, built once at boot by `oxb_app::modules::paper`.
pub struct PaperModule {
    cases: Arc<UseCases>,
}

impl PaperModule {
    /// Wires the use cases on the shared components and the ledger the adapter provides.
    pub fn new(deps: &Deps, ledger: Arc<dyn PaperLedger>, stakes: Arc<dyn PaperStakes>) -> Self {
        Self {
            cases: Arc::new(UseCases::new(
                deps.db.clone(),
                deps.clock.clone(),
                deps.jobs.clone(),
                deps.events.clone(),
                deps.guards.clone(),
                Arc::new(PgPaperRepository),
                ledger,
                stakes,
            )),
        }
    }
}

impl Module for PaperModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }
}

// Tested in `crates/app/tests/paper_http.rs` (`router_operations`).
