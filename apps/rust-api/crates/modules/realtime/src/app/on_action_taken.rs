//! `moderation.actionTaken` (ENG-37, MOD-19): a SUSPEND or a BAN ends the member's sockets; a WARN
//! or a RESTORE leaves them open.

use oxb_infra_queue::{JobError, JobResult};
use oxb_infra_realtime::close_code::SESSION_ENDED;
use oxb_mod_moderation_port::ActionTaken;

use super::UseCases;
use crate::domain::SESSION_ENDED_REASON;

impl UseCases {
    /// Reacts to `actionTaken`. Idempotent: delivery is at least once, in no promised order (ENG-91).
    pub async fn on_action_taken(&self, event: ActionTaken) -> JobResult {
        if event.user_id.is_empty() || !matches!(event.r#type.as_str(), "SUSPEND" | "BAN") {
            return Ok(());
        }
        self.closer
            .close_user(&event.user_id, SESSION_ENDED, SESSION_ENDED_REASON)
            .await
            .map_err(|err| JobError::retry(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use oxb_infra_realtime::close_code::SESSION_ENDED;
    use oxb_mod_moderation_port::ActionTaken;

    use crate::testutil::cases;

    fn action(user: &str, kind: &str) -> ActionTaken {
        serde_json::from_value(serde_json::json!({ "actionId": "a1", "userId": user, "type": kind, "reason": "r", "expiresAt": null })).unwrap()
    }

    #[tokio::test]
    async fn on_action_taken_idempotent() {
        let (cases, closer) = cases();
        for kind in ["WARN", "RESTORE", "SOMETHING"] {
            cases.on_action_taken(action("u1", kind)).await.unwrap();
        }
        cases.on_action_taken(action("", "BAN")).await.unwrap();
        assert!(
            closer.0.lock().unwrap().is_empty(),
            "warn / restore / no member close nothing"
        );
        // SUSPEND and BAN close the member's sockets; a redelivery closes again, harmlessly.
        for kind in ["SUSPEND", "BAN", "BAN"] {
            cases.on_action_taken(action("u1", kind)).await.unwrap();
        }
        let got = closer.0.lock().unwrap().clone();
        assert_eq!(got.len(), 3);
        assert!(
            got.iter()
                .all(|c| c.0 == "u1" && c.1.is_empty() && c.2 == SESSION_ENDED)
        );
    }
}
