use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_moderation_port::{ACTION_TAKEN, ActionTaken};

use super::UseCases;

impl UseCases {
    /// Publishes `actionTaken` into the outbox on the caller's transaction: it commits or rolls back
    /// with the decision (ENG-589).
    pub async fn publish_action_taken(
        &self,
        tx: &mut Tx<'_>,
        event: &ActionTaken,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, ACTION_TAKEN, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    use oxb_mod_moderation_port::{ACTION_TAKEN, ActionTaken};

    use crate::app::testing::{Harness, new_id};

    fn event() -> ActionTaken {
        ActionTaken {
            action_id: new_id(),
            user_id: new_id(),
            r#type: "WARN".into(),
            reason: "SPAM".into(),
            expires_at: None,
        }
    }

    #[tokio::test]
    async fn publish_action_taken_outbox() {
        let Some(h) = Harness::with_outbox() else {
            return;
        };
        let (kept, dropped) = (event(), event());
        let mut tx = h.db.begin().await.unwrap();
        h.cases.publish_action_taken(&mut tx, &kept).await.unwrap();
        tx.commit().await.unwrap();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_action_taken(&mut tx, &dropped)
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        assert_eq!(
            h.outbox_rows(ACTION_TAKEN, "actionId", &kept.action_id)
                .await,
            1
        );
        assert_eq!(
            h.outbox_rows(ACTION_TAKEN, "actionId", &dropped.action_id)
                .await,
            0
        );
    }
}
