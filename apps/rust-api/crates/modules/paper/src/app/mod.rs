//! The use cases of the paper module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx or another module (ENG-583).

mod claim_paper_funds;
pub mod mm_bot;
mod mm_bot_config;
mod mm_bot_ports;
mod mm_bot_quote;
mod paper_account;
mod reset_paper_account;

pub use paper_account::{PaperAccount, PaperWallet};

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError, Tx};
use oxb_kernel_http::{GuardState, Guards};
use oxb_mod_ledger_port::{AssetRef, EntryKind, MemberBalance, Uuid};

use crate::domain::Move;

/// The paper entry to post: `moves` on the member's paper accounts of the asset, balanced against
/// the `paper_faucet` system account (PAP-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaperEntry {
    pub member_id: Uuid,
    pub asset_id: Uuid,
    pub idempotency_key: String,
    pub kind: EntryKind,
    pub reference: String,
    pub moves: Vec<Move>,
}

/// What the module needs of the ledger: the paper asset, a member's paper balances and one entry.
#[async_trait]
pub trait PaperLedger: Send + Sync {
    /// The paper asset (`USDT`); an internal error when the registry has none.
    async fn asset(&self, conn: Conn<'_>) -> Result<AssetRef, AppError>;

    /// The member's paper accounts of the asset with their balances; `lock` keeps the rows locked
    /// until the transaction ends.
    async fn balances(
        &self,
        conn: Conn<'_>,
        member_id: Uuid,
        asset_id: Uuid,
        lock: bool,
    ) -> Result<Vec<MemberBalance>, AppError>;

    /// Posts the entry on the caller's transaction (LED-20: the same key is posted once).
    async fn post(&self, tx: &mut Tx<'_>, entry: &PaperEntry) -> Result<(), AppError>;
}

/// What the module needs of the binary module: whether a stake of the paper book is open (PAP-6).
/// A paper stake sits in the `binary_pool` account, not in a locked balance, so the reset cannot
/// see it in the ledger.
#[async_trait]
pub trait PaperStakes: Send + Sync {
    /// True while the member has a paper binary order in status `open`; read on the caller's
    /// transaction.
    async fn has_open_stake(&self, tx: &mut Tx<'_>, member_id: Uuid) -> Result<bool, AppError>;
}

/// The row of a member's faucet state (table `paper_accounts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaperAccountRow {
    pub user_id: Uuid,
    pub last_claimed_at: Option<DateTime<Utc>>,
    pub claims: i32,
    pub resets: i32,
}

/// The table `paper_accounts`.
#[async_trait]
pub trait PaperRepository: Send + Sync {
    /// The row of the member, created on first use and locked until the transaction ends.
    async fn lock(
        &self,
        tx: &mut Tx<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<PaperAccountRow, DbError>;

    /// The row of the member without a lock, `None` before the first use.
    async fn find(&self, conn: Conn<'_>, user_id: Uuid)
    -> Result<Option<PaperAccountRow>, DbError>;

    /// Counts a claim made at `now`.
    async fn record_claim(
        &self,
        tx: &mut Tx<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// Counts a reset made at `now`.
    async fn record_reset(
        &self,
        tx: &mut Tx<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
}

/// The use cases of the module on their shared components.
// `jobs` and `events` are read by the use cases the generators add.
#[allow(dead_code)]
pub struct UseCases {
    pub(crate) db: Db,
    pub(crate) clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
    pub(crate) repo: Arc<dyn PaperRepository>,
    pub(crate) ledger: Arc<dyn PaperLedger>,
    pub(crate) stakes: Arc<dyn PaperStakes>,
    guards: Arc<Guards>,
}

impl UseCases {
    /// Binds the use cases to their components.
    #[allow(clippy::too_many_arguments)] // the shared components plus the two ports
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        jobs: Arc<dyn Queue>,
        events: Arc<dyn Publisher>,
        guards: Arc<Guards>,
        repo: Arc<dyn PaperRepository>,
        ledger: Arc<dyn PaperLedger>,
        stakes: Arc<dyn PaperStakes>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
            repo,
            ledger,
            stakes,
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
