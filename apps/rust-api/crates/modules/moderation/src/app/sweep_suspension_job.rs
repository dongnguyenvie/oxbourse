//! `sweep-suspension`: ends the suspensions whose job was lost.

use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;
use crate::domain::SWEEP_LIMIT;

impl UseCases {
    /// The run of `sweep-suspension`. Idempotent: a tick can run twice (ENG-486).
    pub async fn run_sweep_suspension(&self) -> JobResult {
        let expired = self
            .consumers
            .accounts
            .expired_suspensions(self.clock.now(), SWEEP_LIMIT)
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        for user_id in expired {
            if let Err(e) = self.end_suspension(&user_id, None).await {
                tracing::error!(user_id = %user_id, error = %e, "moderation: ending a suspension failed");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn run_sweep_suspension_idempotent() {
        let Some(h) = Harness::with_db() else { return };
        let now = h.clock.now();
        let ended: Vec<_> = (0..3).map(|_| h.member("SUSPENDED")).collect();
        for id in &ended {
            h.set_state(id, "SUSPENDED", Some(now - Duration::minutes(5)));
        }
        let running = h.member("SUSPENDED");
        h.set_state(&running, "SUSPENDED", Some(now + Duration::hours(1)));
        let active = h.user();

        h.cases.run_sweep_suspension().await.unwrap();
        assert!(ended.iter().all(|i| h.status_of(i) == "ACTIVE"));
        assert_eq!(h.status_of(&running), "SUSPENDED");
        assert_eq!(h.status_of(&active), "ACTIVE");
        let rows = h.audit_of("user.restore").len();
        assert_eq!(rows, 3);

        h.cases.run_sweep_suspension().await.unwrap();
        assert_eq!(h.audit_of("user.restore").len(), rows);
        h.clock.advance(Duration::hours(2));
        h.cases.run_sweep_suspension().await.unwrap();
        assert_eq!(h.status_of(&running), "ACTIVE");
    }
}
