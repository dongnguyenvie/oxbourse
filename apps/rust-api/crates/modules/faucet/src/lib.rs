//! `oxb_mod_faucet`: the demo faucet (faucet.md FCT-1..24): the public flags, member top-ups and
//! staff grants from the `system:faucet` ledger account within the caps of `FAUCET_LIMITS`, the
//! staff pause switch and the issued totals. Money moves only through the ledger (`Funds`).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `FaucetModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_kernel_money::Amount;
use oxb_kernel_platform::{Deps, Module, ModuleRouter};

use crate::app::{Components, FaucetSettings, UseCases};
pub use crate::app::{Funds, GrantPosting, Members, Providers};
use crate::domain::Caps;
/// The ledger DTOs the `oxb_app` adapter of [`Funds`] builds its entry with.
pub use oxb_mod_ledger_port as ledger_port;

/// Reads whether this deploy ever issued faucet money, for the wallet's withdrawal refusal
/// (FCT-12).
pub struct IssuedGrants {
    db: oxb_kernel_db::Db,
}

impl IssuedGrants {
    /// Wires the reader: no query.
    #[must_use]
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
        }
    }

    /// Whether any grant exists, whatever `DEMO_FAUCET_ENABLED` says now.
    ///
    /// # Errors
    /// A database error.
    pub async fn any(&self) -> Result<bool, oxb_kernel_core::AppError> {
        use crate::app::Repository as _;
        Ok(infra::PgStore.any_grant(self.db.conn()).await?)
    }
}

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "faucet";

/// The faucet module, built once at boot by `oxb_app::modules::faucet`.
pub struct FaucetModule {
    cases: Arc<UseCases>,
}

impl FaucetModule {
    /// Wires the use cases on the shared components and the adapters of the other modules.
    pub fn new(deps: &Deps, providers: Providers) -> Self {
        Self {
            cases: Arc::new(UseCases::new(Components {
                repo: Arc::new(infra::PgStore),
                settings: settings(&deps.config.faucet),
                db: deps.db.clone(),
                clock: deps.clock.clone(),
                limiter: deps.ratelimit.clone(),
                audit: deps.audit.clone(),
                guards: deps.guards.clone(),
                providers,
            })),
        }
    }
}

/// `DEMO_FAUCET_ENABLED` and `FAUCET_LIMITS` (FCT-1, FCT-3) as the use cases read them; a cap
/// beyond the ledger's range drops that asset (config checks the format at boot).
fn settings(c: &oxb_kernel_config::Faucet) -> FaucetSettings {
    let limits = c
        .limits
        .iter()
        .filter_map(|l| {
            let per_request = i128::try_from(l.per_request).ok()?;
            let per_day = i128::try_from(l.per_day).ok()?;
            Some((
                l.asset.clone(),
                Caps {
                    per_request: Amount::from_minor(per_request),
                    per_day: Amount::from_minor(per_day),
                },
            ))
        })
        .collect();
    FaucetSettings {
        enabled: c.enabled,
        limits,
    }
}

impl Module for FaucetModule {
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
    #[ignore = "test ticket: OXB-15.37: router exposes the operations of the module under tag faucet"]
    fn router_operations() {}
}
