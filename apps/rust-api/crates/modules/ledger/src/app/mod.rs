//! The use cases of the ledger module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx. [`Ledger`] is what other modules use, through `oxb_app` adapters (ENG-583).

mod accounts;
mod admin_approve_ledger_adjustment;
mod admin_ledger_adjustments;
mod admin_reject_ledger_adjustment;
mod admin_request_ledger_adjustment;
mod admin_run_reconciliation;
mod audit;
mod create_transfer;
mod ledger;
mod list_balances;
mod list_ledger_entries;
mod partition_maintenance_job;
mod publish_reconciliation_drifted;
mod reconcile_job;
pub mod writer;

pub use accounts::Accounts;
pub use admin_ledger_adjustments::AdjustmentsFilter;
pub use admin_request_ledger_adjustment::RequestAdjustmentInput;
pub use audit::Meta;
pub use create_transfer::{CreateTransfer, CreateTransferInput};
pub use ledger::{Ledger, NewTransfer};
pub use list_balances::{ListBalances, ListBalancesFilter};
pub use list_ledger_entries::{ListLedgerEntries, ListLedgerEntriesFilter};
pub use oxb_mod_admin_port::StaffAction;
pub use oxb_mod_ledger_port::{EngineAccount, EngineEntry, EngineOp, EnginePosting, EventDecoder};
pub use writer::LedgerWriter;

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use oxb_kernel_http::{GuardState, Guards};

use crate::domain::reconcile::SourceLock;

/// The use cases of the module on their shared components.
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
    ledger: Arc<Ledger>,
    guards: Arc<Guards>,
    audit: Arc<dyn Audit>,
    /// The lock sources the reconciliation counts next to holds (LED-53).
    locks: Vec<Arc<dyn LockSource>>,
}

/// A lock source other than holds (LED-10, LED-53): what a module keeps in members' `locked`
/// accounts by entries of its own, read on the reconciliation run's snapshot transaction `tx`, so
/// the source and the balances are of one moment (the `oxb_app` adapter forwards to the module
/// that owns it, ENG-583).
#[async_trait]
pub trait LockSource: Send + Sync {
    /// Every non-zero amount the source keeps, one per member `locked` account at most.
    async fn locks(&self, tx: &mut Tx<'_>) -> Result<Vec<SourceLock>, AppError>;
}

/// What the staff operations ask of the admin side: the audit row of a staff action, written in
/// the caller's transaction (ENG-583; the `oxb_app` adapter forwards to the admin `AuditProvider`).
#[async_trait]
pub trait Audit: Send + Sync {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError>;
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
        audit: Arc<dyn Audit>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
            ledger,
            guards,
            audit,
            locks: Vec::new(),
        }
    }

    /// The use cases whose reconciliation counts `locks` next to holds (LED-10, LED-53).
    #[must_use]
    pub fn with_lock_sources(mut self, locks: Vec<Arc<dyn LockSource>>) -> Self {
        self.locks = locks;
        self
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
