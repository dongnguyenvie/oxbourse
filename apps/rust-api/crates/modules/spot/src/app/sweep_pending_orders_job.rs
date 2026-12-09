//! `spot.sweep-pending-orders` (SPT-14): every minute, resolves the `pending` orders older than
//! [`PENDING_STALE`] against the command log, so a crash after the order commit or an append whose
//! outcome is unknown never locks funds for good.
//!
//! Per shard: the head `H` of `cmd.spot.<shard>` is read after every stale order's append attempt
//! ended (it is older than [`PENDING_STALE`]), so each of their place commands that was stored is
//! at or below `H`. Once the projector's cursor reaches `H`, every stored place command has been
//! projected, and a place command that reached a book left `pending` (`OrderAccepted` or a
//! reject). A stale order still `pending` then reached no book: never stored (`engine_unavailable`)
//! or answered `UnknownSymbol` / `Malformed` before its `command_seq` was stored (that reason).
//! The sweep rejects it and releases its hold under the shard's cursor lock, so it never races the
//! projector. Replay-safe: every write is guarded on `pending`, the release key is the order's one
//! [`release_key`](crate::domain::release_key); a run can repeat or overlap another (ENG-486).

use std::time::Duration;

use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_core::AppError;

use super::UseCases;
use super::projector::reject_and_release;
use crate::domain::{ENGINE_UNAVAILABLE, PENDING_STALE, bookless_reason};
use crate::infra;

/// Orders one run resolves per shard; the rest wait for the next run.
const BATCH: i64 = 500;

/// How long a run waits for the projector to reach the head before it leaves the shard to the
/// next run.
const CATCH_UP: Duration = Duration::from_secs(10);

/// How long the read of a projected command's event record may take.
const ANSWER_WAIT: Duration = Duration::from_secs(2);

/// Between two reads of the projector's cursor.
const POLL: Duration = Duration::from_millis(200);

/// What a sweep did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Swept {
    /// Stale `pending` orders rejected and released.
    pub released: usize,
    /// Shards left to the next run: their projector had not reached the head.
    pub deferred: usize,
}

fn retry(e: &AppError) -> JobError {
    JobError::retry(e.to_string())
}

impl UseCases {
    /// The run of `sweep-pending-orders` (SPT-14).
    pub async fn run_sweep_pending_orders(&self) -> JobResult {
        let swept = self
            .sweep_pending_orders(CATCH_UP)
            .await
            .map_err(|e| retry(&e))?;
        if swept.released > 0 || swept.deferred > 0 {
            tracing::info!(
                released = swept.released,
                deferred = swept.deferred,
                "spot: stale pending orders swept"
            );
        }
        Ok(())
    }

    /// One sweep of every shard of `ENGINE_SHARDS`, waiting at most `catch_up` per shard for its
    /// projector (see the module doc).
    ///
    /// # Errors
    /// A failure of the database or the event log.
    pub async fn sweep_pending_orders(&self, catch_up: Duration) -> Result<Swept, AppError> {
        let mut swept = Swept::default();
        let shards: std::collections::BTreeSet<u32> =
            self.engine.shards.values().copied().collect();
        for shard in shards {
            match self.sweep_shard(shard, catch_up).await? {
                Some(n) => swept.released += n,
                None => swept.deferred += 1,
            }
        }
        Ok(swept)
    }

    /// The released count of `shard`, or `None` when its projector did not reach the head.
    async fn sweep_shard(&self, shard: u32, catch_up: Duration) -> Result<Option<usize>, AppError> {
        let db_shard = i32::try_from(shard).map_err(AppError::internal)?;
        let stale = chrono::Duration::from_std(PENDING_STALE).map_err(AppError::internal)?;
        let before = self.clock.now() - stale;
        if infra::stale_pending(self.db.conn(), db_shard, before, BATCH)
            .await?
            .is_empty()
        {
            return Ok(Some(0));
        }
        let head =
            i64::try_from(self.engine.matching.head(shard).await?).map_err(AppError::internal)?;
        let deadline = tokio::time::Instant::now() + catch_up;
        while infra::cursor(self.db.conn(), db_shard).await? < head {
            if tokio::time::Instant::now() >= deadline {
                return Ok(None);
            }
            tokio::time::sleep(POLL).await;
        }

        // Read again: the projector may have ended some of them meanwhile. The reason of an order
        // whose command was stored is its record's outcome (read before the lock).
        let orders = infra::stale_pending(self.db.conn(), db_shard, before, BATCH).await?;
        let mut reasons = Vec::with_capacity(orders.len());
        for (id, seq) in orders {
            let reason = match seq {
                None => ENGINE_UNAVAILABLE,
                Some(seq) if seq > head => continue,
                Some(seq) => {
                    let at = u64::try_from(seq).map_err(AppError::internal)?;
                    let answer = self.engine.matching.answer(shard, at, ANSWER_WAIT).await?;
                    // A command that reached a book is the projector's, whatever its row says.
                    let Some(reason) = answer.as_ref().and_then(|a| bookless_reason(&a.outcome))
                    else {
                        tracing::warn!(
                            order = id,
                            shard,
                            seq,
                            "spot: pending order its record does not end"
                        );
                        continue;
                    };
                    reason
                }
            };
            reasons.push((id, reason));
        }

        let mut tx = self.db.begin().await?;
        // Serializes with the projector, which moves the cursor under this lock.
        let cursor = infra::lock_cursor(&mut tx, db_shard).await?;
        if cursor < head {
            return Ok(None);
        }
        let now = self.clock.now();
        let mut released = 0;
        for (id, reason) in reasons {
            if reject_and_release(&*self.funds, &mut tx, id, reason, now).await? {
                tracing::warn!(
                    order = id,
                    shard,
                    reason,
                    "spot: stale pending order released"
                );
                released += 1;
            }
        }
        tx.commit().await?;
        Ok(Some(released))
    }
}
