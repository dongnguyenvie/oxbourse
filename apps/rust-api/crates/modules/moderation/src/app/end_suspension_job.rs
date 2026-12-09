//! `end-suspension` (MOD-19): a suspension that reached its end lifts. The job is enqueued with the
//! suspension (delayed to its end, id `suspension-end:<actionId>`) and `sweep-suspension` catches
//! the ones it missed.

use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::MemberStatus;
use serde_json::json;

use super::audit::{ENTITY_USER, Entry};
use super::{Meta, UseCases};
use crate::domain::Transition;
use crate::domain::jobs::EndSuspensionPayload;

impl UseCases {
    /// The run of `end-suspension`. Idempotent: delivery is at least once (ENG-485).
    pub async fn run_end_suspension(&self, payload: EndSuspensionPayload) -> JobResult {
        self.end_suspension(&payload.user_id, Some(&payload.action_id))
            .await
            .map_err(|e| JobError::retry(e.to_string()))
    }

    /// Lifts the suspension of the member when it ended; nothing otherwise. With an `action_id`,
    /// only when it is still the member's latest suspension.
    pub async fn end_suspension(
        &self,
        user_id: &str,
        action_id: Option<&str>,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        let Some(state) = self
            .consumers
            .accounts
            .state(self.db.conn(), user_id)
            .await?
        else {
            return Ok(());
        };
        let ended = state.suspended_until.is_some_and(|u| u <= now);
        if state.status != MemberStatus::Suspended.as_str() || !ended {
            return Ok(());
        }
        let latest = self.repo.latest_suspend_id(self.db.conn(), user_id).await?;
        if let Some(id) = action_id.filter(|a| !a.is_empty())
            && latest.as_deref() != Some(id)
        {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        let done = async {
            self.consumers
                .accounts
                .set_status(
                    &mut tx,
                    user_id,
                    &Transition {
                        status: MemberStatus::Active.as_str().to_owned(),
                        suspended_until: None,
                    },
                )
                .await?;
            self.record(
                &mut tx,
                &Meta::default(),
                Entry {
                    actor_id: None,
                    action: "user.restore",
                    entity: ENTITY_USER,
                    entity_id: user_id.to_owned(),
                    target_user_id: Some(user_id),
                    before: Some(json!({
                        "status": MemberStatus::Suspended.as_str(),
                        "suspendedUntil": state.suspended_until,
                    })),
                    after: Some(json!({
                        "status": MemberStatus::Active.as_str(),
                        "suspendedUntil": null,
                        "reason": "suspension_expired",
                        "actionId": latest,
                    })),
                },
            )
            .await
        }
        .await;
        match done {
            Ok(()) => Ok(tx.commit().await?),
            Err(e) => {
                let _ = tx.rollback().await;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::ModerationActionType as T;

    use crate::app::testing::Harness;
    use crate::domain::jobs::EndSuspensionPayload;

    #[tokio::test]
    async fn end_suspension_job() {
        let Some(h) = Harness::with_db() else { return };
        let user = h.user();
        let first = h.act(&user, T::Suspend, Some(3)).await;
        let restores = |h: &Harness| {
            h.audit_of("user.restore")
                .iter()
                .filter(|e| e.entity_id.as_deref() == Some(user.as_str()))
                .count()
        };

        // Not ended: nothing changes.
        h.cases.end_suspension(&user, None).await.unwrap();
        assert_eq!(h.status_of(&user), "SUSPENDED");
        h.clock.advance(chrono::Duration::days(4));
        // Ended, but another action's job: nothing changes.
        h.cases
            .end_suspension(&user, Some(&new_other()))
            .await
            .unwrap();
        assert_eq!(h.status_of(&user), "SUSPENDED");
        // The matching action lifts it, once.
        h.cases
            .end_suspension(&user, Some(&first.id))
            .await
            .unwrap();
        assert_eq!(h.status_of(&user), "ACTIVE");
        assert_eq!(restores(&h), 1);
        h.cases
            .end_suspension(&user, Some(&first.id))
            .await
            .unwrap();
        h.cases.end_suspension(&user, None).await.unwrap();
        assert_eq!(restores(&h), 1);
        let e = &h.audit_of("user.restore")[0];
        assert_eq!(
            e.after_state.as_ref().unwrap()["reason"],
            "suspension_expired"
        );

        // A job of the old suspension leaves the newer one alone; an unknown member is no error.
        let second = h.act(&user, T::Suspend, Some(2)).await;
        h.clock.advance(chrono::Duration::days(3));
        let old = EndSuspensionPayload {
            user_id: user.clone(),
            action_id: first.id.clone(),
        };
        h.cases.run_end_suspension(old).await.unwrap();
        assert_eq!(h.status_of(&user), "SUSPENDED");
        let now = EndSuspensionPayload {
            user_id: user.clone(),
            action_id: second.id,
        };
        h.cases.run_end_suspension(now).await.unwrap();
        assert_eq!(h.status_of(&user), "ACTIVE");
        assert_eq!(restores(&h), 2);
        h.cases
            .end_suspension(&crate::app::testing::new_id(), None)
            .await
            .unwrap();
    }

    fn new_other() -> String {
        crate::app::testing::new_id()
    }
}
