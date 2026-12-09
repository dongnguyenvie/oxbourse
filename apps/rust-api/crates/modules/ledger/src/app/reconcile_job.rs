//! Reconciliation (LED-50, LED-53): the hourly job, the staff request that queues a run, and the
//! reads of recorded runs. A run reads the ledger in one snapshot, records what differs, raises
//! the metric and the `ledger.reconciliationDrifted` alert, and never corrects a balance.

use chrono::{DateTime, Utc};
use oxb_infra_queue::{EnqueueOptions, JobError, JobResult, QueueExt};
use oxb_kernel_core::paging::{self, Page, PageInput};
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::DbError;
use oxb_mod_ledger_port::{ReconciliationDrifted, Uuid};
use serde::{Deserialize, Serialize};

use super::UseCases;
use crate::domain::jobs::{RECONCILE, ReconcilePayload};
use crate::domain::reconcile::{Check, Drift, Run, RunStatus, Trigger};
use crate::infra::{metrics, reconcile as store};

/// The keyset of a runs page (ENG-61).
#[derive(Serialize, Deserialize)]
struct RunCursor {
    at: DateTime<Utc>,
    id: Uuid,
}

fn retry(e: &DbError) -> JobError {
    JobError::retry(e.to_string())
}

impl UseCases {
    /// The run of `ledger.reconcile`. Idempotent: a replayed staff job finds its run finished and
    /// does nothing; a replayed hourly tick records one more read-only run (ENG-486).
    pub async fn run_reconcile(&self, payload: ReconcilePayload) -> JobResult {
        let id = if let Some(id) = payload.run_id {
            id
        } else {
            {
                let id = ids::new();
                store::insert_run(
                    self.db.conn(),
                    id,
                    Trigger::Schedule,
                    None,
                    self.clock.now(),
                )
                .await
                .map_err(|e| retry(&e))?;
                id
            }
        };
        if !store::start_run(self.db.conn(), id, self.clock.now())
            .await
            .map_err(|e| retry(&e))?
        {
            return Ok(());
        }
        let drifts = match self.checks().await {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!(run_id = %id, err = %e, "ledger reconciliation failed");
                metrics::failed();
                store::fail_run(self.db.conn(), id, &e.to_string(), self.clock.now())
                    .await
                    .map_err(|e| retry(&e))?;
                // The run is recorded as failed; the next hourly tick tries again.
                return Err(JobError::permanent(e.to_string()));
            }
        };
        let now = self.clock.now();
        let drift_ids: Vec<Uuid> = drifts.iter().map(|_| ids::new()).collect();
        let mut tx = self.db.begin().await.map_err(|e| retry(&e))?;
        store::finish_run(&mut tx, id, &drifts, &drift_ids, now)
            .await
            .map_err(|e| retry(&e))?;
        if !drifts.is_empty() {
            self.publish_reconciliation_drifted(&mut tx, &ReconciliationDrifted { run_id: id })
                .await
                .map_err(|e| JobError::retry(e.to_string()))?;
        }
        tx.commit().await.map_err(|e| retry(&e))?;
        metrics::completed(&drifts, now.timestamp());
        if drifts.is_empty() {
            tracing::info!(run_id = %id, "ledger reconciliation ok");
        } else {
            tracing::error!(
                run_id = %id,
                drift_count = drifts.len(),
                alert = "ledger_reconciliation_drift",
                "ledger reconciliation drift"
            );
        }
        Ok(())
    }

    /// Every check of LED-53 in one read-only snapshot of the ledger.
    async fn checks(&self) -> Result<Vec<Drift>, DbError> {
        let mut tx = self.db.begin().await?;
        store::snapshot(&mut tx).await?;
        let mut out = Vec::new();
        for c in Check::ALL {
            out.extend(store::check(&mut tx, c).await?);
        }
        tx.rollback().await?;
        Ok(out)
    }

    /// A staff request from the admin console (LED-50): records a `queued` run and queues the job
    /// that makes it. `staff_id` is the admin account.
    ///
    /// # Errors
    /// A database or queue failure.
    pub async fn request_reconciliation(&self, staff_id: Uuid) -> Result<Run, AppError> {
        let id = ids::new();
        store::insert_run(
            self.db.conn(),
            id,
            Trigger::Staff,
            Some(staff_id),
            self.clock.now(),
        )
        .await?;
        let opts = EnqueueOptions {
            dedupe_id: Some(format!("ledger:reconcile:{id}")),
            ..EnqueueOptions::default()
        };
        if let Err(e) = self
            .jobs
            .enqueue_json(RECONCILE, &ReconcilePayload { run_id: Some(id) }, opts)
            .await
        {
            store::fail_run(self.db.conn(), id, "not queued", self.clock.now()).await?;
            return Err(AppError::internal(e));
        }
        store::run(self.db.conn(), id)
            .await?
            .ok_or_else(|| AppError::internal("reconciliation run vanished"))
    }

    /// Recorded runs, newest first (ENG-61).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, or a database failure.
    pub async fn reconciliation_runs(&self, input: &PageInput) -> Result<Page<Run>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<RunCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let limit = i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX);
        let rows = store::runs(self.db.conn(), after, limit).await?;
        paging::build(rows, input, |r: &Run| RunCursor {
            at: r.created_at,
            id: r.id,
        })
    }

    /// One run and the drift it recorded; `None` when unknown.
    ///
    /// # Errors
    /// A database failure.
    pub async fn reconciliation_run(
        &self,
        id: Uuid,
    ) -> Result<Option<(Run, Vec<Drift>)>, AppError> {
        let Some(run) = store::run(self.db.conn(), id).await? else {
            return Ok(None);
        };
        let drifts = if run.status == RunStatus::Drift {
            store::run_drifts(self.db.conn(), id).await?
        } else {
            Vec::new()
        };
        Ok(Some((run, drifts)))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: integration: a balanced ledger records an ok run; a corrupted cached balance records one balance_cache drift, the metric and one outbox event; a replayed staff job does nothing"]
    fn run_reconcile_records_drift() {}
}
