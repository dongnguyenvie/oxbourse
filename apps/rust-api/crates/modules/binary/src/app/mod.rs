//! The use cases of the binary module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx or another module (ENG-583).

mod advance_rounds_job;

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError};
use uuid::Uuid;

use crate::domain::rounds::{IndexTick, RoundTimes};

/// What the module needs of market data: the index ticks of a symbol (MKD-2, MKD-4).
#[async_trait]
pub trait IndexTicks: Send + Sync {
    /// The first tick of `index_symbol` (e.g. `BTC-USDT`) at or after `at`, or `None` while the
    /// index log has none.
    async fn first_at_or_after(
        &self,
        index_symbol: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<IndexTick>, AppError>;
}

/// An enabled symbol as the scheduler sees it (table `binary_symbols`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerSymbol {
    pub id: Uuid,
    pub round_seconds: i64,
}

/// A round past one of its boundaries, with the index it is priced on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueRound {
    pub id: Uuid,
    pub index_symbol: String,
    /// `locks_at` of a round due to lock, `settles_at` of a round due to settle.
    pub boundary: DateTime<Utc>,
}

/// The rounds of `binary_rounds` as the scheduler moves them (BIN-2, BIN-3, BIN-14). Every
/// transition is guarded on the status it leaves, so a run repeated or racing another changes a
/// round once (ENG-486).
#[async_trait]
pub trait RoundRepository: Send + Sync {
    /// The enabled symbols.
    async fn enabled_symbols(&self, conn: Conn<'_>) -> Result<Vec<SchedulerSymbol>, DbError>;

    /// Creates the round of `symbol` at `times` as `scheduled` with the symbol's payout rate, unless
    /// the symbol already has one at `opens_at`.
    async fn ensure_round(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        symbol_id: Uuid,
        times: RoundTimes,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// `scheduled` rounds with `opens_at` ≤ `now` < `locks_at` become `open`, the symbol's payout
    /// rate copied onto them (BIN-18); `scheduled` rounds already past `locks_at` (the scheduler was
    /// down) never took an order and become `void`. Returns the rounds opened.
    async fn open_due(&self, conn: Conn<'_>, now: DateTime<Utc>) -> Result<u64, DbError>;

    /// `open` rounds with `locks_at` ≤ `now`, oldest first.
    async fn due_to_lock(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<DueRound>, DbError>;

    /// `locked` rounds with `settles_at` ≤ `now`, oldest first.
    async fn due_to_settle(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<DueRound>, DbError>;

    /// `open` → `locked` with the open price and its tick; false when the round was not `open`.
    async fn lock(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        tick: &IndexTick,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    /// `locked` → `settling` with the close price and its tick; false when the round was not
    /// `locked`.
    async fn begin_settle(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        tick: &IndexTick,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    /// `open` or `locked` → `void` (BIN-14); false when the round was in neither.
    async fn void(&self, conn: Conn<'_>, id: Uuid, now: DateTime<Utc>) -> Result<bool, DbError>;
}

/// The use cases of the module on their shared components.
// `jobs` and `events` are read by the use cases later phases add.
#[allow(dead_code)]
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
    rounds: Arc<dyn RoundRepository>,
    index: Arc<dyn IndexTicks>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        jobs: Arc<dyn Queue>,
        events: Arc<dyn Publisher>,
        rounds: Arc<dyn RoundRepository>,
        index: Arc<dyn IndexTicks>,
    ) -> Self {
        Self {
            db,
            clock,
            jobs,
            events,
            rounds,
            index,
        }
    }
}
