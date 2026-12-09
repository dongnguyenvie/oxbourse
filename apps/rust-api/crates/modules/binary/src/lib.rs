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

use oxb_kernel_platform::{Deps, Module, ModuleRouter};

use crate::app::UseCases;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "binary";

/// The binary module, built once at boot by `oxb_app::modules::binary`.
pub struct BinaryModule {
    cases: Arc<UseCases>,
}

impl BinaryModule {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps) -> Self {
        Self {
            cases: Arc::new(UseCases::new(
                deps.db.clone(),
                deps.clock.clone(),
                deps.jobs.clone(),
                deps.events.clone(),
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
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: router exposes the operations of the module under tag binary"]
    fn router_operations() {}
}
