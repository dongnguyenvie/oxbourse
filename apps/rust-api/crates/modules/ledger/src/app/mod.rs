//! The use cases of the ledger module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx. [`Ledger`] is what other modules use, through `oxb_app` adapters (ENG-583).

mod create_transfer;
mod ledger;
mod list_balances;
mod list_ledger_entries;
mod partition_maintenance_job;
mod publish_reconciliation_drifted;
mod reconcile_job;
pub mod writer;

pub use create_transfer::{CreateTransfer, CreateTransferInput};
pub use ledger::Ledger;
pub use list_balances::{ListBalances, ListBalancesFilter};
pub use list_ledger_entries::{ListLedgerEntries, ListLedgerEntriesFilter};
pub use writer::{EngineAccount, EngineEntry, EngineOp, EnginePosting, EventDecoder, LedgerWriter};

use std::sync::Arc;

use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::Clock;
use oxb_kernel_db::Db;
use oxb_kernel_http::{GuardState, Guards};

/// The use cases of the module on their shared components.
// The fields are read by the use cases the generators add.
#[allow(dead_code)]
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
    ledger: Arc<Ledger>,
    guards: Arc<Guards>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        jobs: Arc<dyn Queue>,
        events: Arc<dyn Publisher>,
        ledger: Arc<Ledger>,
        guards: Arc<Guards>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
            ledger,
            guards,
        }
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
