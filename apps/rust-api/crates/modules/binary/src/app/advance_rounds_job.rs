//! `binary.advance-rounds` (BIN-2, BIN-3, BIN-14): every second, keeps the current and next round
//! of each enabled symbol created, opens the rounds whose time came, locks the rounds past
//! `locks_at` on the index at lock and moves the rounds past `settles_at` to `settling` on the
//! index at settle; a round without a valid index price at either boundary becomes `void`.
//! Then it settles the `settling` rounds and refunds the `void` ones (BIN-23, `settle_rounds`).

use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_db::DbError;
use uuid::Uuid;

use super::{DueRound, UseCases};
use crate::domain::rounds::{BoundaryPrice, boundary_price, rounds_to_ensure};

/// Rounds one run moves per boundary; the rest wait for the next run.
const BATCH: i64 = 200;

/// Which boundary a [`DueRound`] is at.
#[derive(Debug, Clone, Copy)]
enum Boundary {
    Lock,
    Settle,
}

fn retry(e: &DbError) -> JobError {
    JobError::retry(e.to_string())
}

impl UseCases {
    /// The run of `advance-rounds`. Idempotent: a tick can run twice (ENG-486); every write is
    /// guarded on the status it leaves, and the prices come from the index log, not the run time.
    pub async fn run_advance_rounds(&self) -> JobResult {
        let now = self.clock.now();

        for symbol in self
            .rounds
            .enabled_symbols(self.db.conn())
            .await
            .map_err(|e| retry(&e))?
        {
            for times in rounds_to_ensure(now, symbol.round_seconds) {
                self.rounds
                    .ensure_round(self.db.conn(), Uuid::now_v7(), symbol.id, times, now)
                    .await
                    .map_err(|e| retry(&e))?;
            }
        }

        let opened = self
            .rounds
            .open_due(self.db.conn(), now)
            .await
            .map_err(|e| retry(&e))?;
        if !opened.is_empty() {
            tracing::debug!(opened = opened.len(), "binary: rounds opened or voided");
        }
        for id in opened {
            self.publish_round(id).await;
        }

        let due = self
            .rounds
            .due_to_lock(self.db.conn(), now, BATCH)
            .await
            .map_err(|e| retry(&e))?;
        for round in due {
            self.price_round(&round, Boundary::Lock, now).await?;
        }

        let due = self
            .rounds
            .due_to_settle(self.db.conn(), now, BATCH)
            .await
            .map_err(|e| retry(&e))?;
        for round in due {
            self.price_round(&round, Boundary::Settle, now).await?;
        }

        self.settle_rounds(now).await
    }

    /// Locks or settles one round on the first index tick at or after its boundary (BIN-3), voids
    /// it when there is no valid one (BIN-14), or leaves it for the next run.
    async fn price_round(
        &self,
        round: &DueRound,
        boundary: Boundary,
        now: chrono::DateTime<chrono::Utc>,
    ) -> JobResult {
        let first = self
            .index
            .first_at_or_after(&round.index_symbol, round.boundary)
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let moved = match boundary_price(round.boundary, first, now) {
            BoundaryPrice::Wait => return Ok(()),
            BoundaryPrice::Price(tick) => match boundary {
                Boundary::Lock => self.rounds.lock(self.db.conn(), round.id, &tick, now).await,
                Boundary::Settle => {
                    self.rounds
                        .begin_settle(self.db.conn(), round.id, &tick, now)
                        .await
                }
            },
            BoundaryPrice::Missing => {
                tracing::warn!(
                    round = %round.id,
                    index = %round.index_symbol,
                    ?boundary,
                    "binary: no index price at the boundary, round void (BIN-14)"
                );
                self.rounds.void(self.db.conn(), round.id, now).await
            }
        }
        .map_err(|e| retry(&e))?;
        if moved {
            tracing::debug!(round = %round.id, ?boundary, "binary: round moved");
            self.publish_round(round.id).await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: run_advance_rounds is idempotent"]
    fn run_advance_rounds_idempotent() {}

    #[test]
    #[ignore = "test ticket: replay: the same index log locks and settles the same rounds at the same prices"]
    fn run_advance_rounds_replay() {}
}
