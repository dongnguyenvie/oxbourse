//! The use cases of the ledger module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx. [`Ledger`] is what other modules use, through `oxb_app` adapters (ENG-583).

mod ledger;
mod partition_maintenance_job;
mod publish_reconciliation_drifted;
mod reconcile_job;
pub mod writer;

pub use ledger::Ledger;
pub use writer::{EngineEntry, EnginePosting, EventDecoder, LedgerWriter};

use std::sync::Arc;

use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::Clock;
use oxb_kernel_db::Db;

/// The use cases of the module on their shared components.
// The fields are read by the use cases the generators add.
#[allow(dead_code)]
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        jobs: Arc<dyn Queue>,
        events: Arc<dyn Publisher>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
        }
    }
}
