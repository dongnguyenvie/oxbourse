//! `oxb_mod_wallet`: the on-chain wallet (wallet.md): withdrawal requests, their checks, holds and
//! approval states (WAL-20, WAL-21, WAL-26, WAL-28, WAL-29, XAD-30), on the asset registry (WAL-2).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `WalletModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module, ModuleRouter};

use crate::app::{Components, UseCases};
pub use crate::app::{DepositRisk, Funds, Members, Providers, Staff, StepUp};
/// The ledger DTOs of [`Funds`], for the `oxb_app` adapter.
pub use oxb_mod_ledger_port as ledger_port;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "wallet";

/// The wallet module, built once at boot by `oxb_app::modules::wallet`.
pub struct WalletModule {
    cases: Arc<UseCases>,
}

impl WalletModule {
    /// Wires the use cases on the shared components and the adapters of the other modules.
    pub fn new(deps: &Deps, providers: Providers) -> Self {
        Self {
            cases: Arc::new(UseCases::new(Components {
                repo: Arc::new(infra::PgStore),
                db: deps.db.clone(),
                clock: deps.clock.clone(),
                jobs: deps.jobs.clone(),
                events: deps.events.clone(),
                audit: deps.audit.clone(),
                guards: deps.guards.clone(),
                providers,
            })),
        }
    }
}

impl Module for WalletModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: router exposes the operations of the module under tag wallet"]
    fn router_operations() {}
}
