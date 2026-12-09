use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_chats_port::{MESSAGE_SENT, MessageSent};

use super::UseCases;

impl UseCases {
    /// Publishes `messageSent` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_message_sent(
        &self,
        tx: &mut Tx<'_>,
        event: &MessageSent,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, MESSAGE_SENT, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_mod_chats_port::{MESSAGE_SENT, MessageSent};

    #[tokio::test]
    async fn publish_message_sent_outbox() {
        let Some(h) = Harness::pg() else { return };
        // rolled back with the transaction: no row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_message_sent(
                &mut tx,
                &MessageSent {
                    message_id: id.clone(),
                    conversation_id: "c".into(),
                    sender_id: "s".into(),
                    recipient_id: "r".into(),
                    kind: "TEXT".into(),
                    text: None,
                    first: false,
                    created_at: chrono::Utc::now(),
                },
            )
            .await
            .unwrap();
        drop(tx);
        assert_eq!(h.outbox_rows(MESSAGE_SENT, "messageId", &id).await, 0);
        // committed with it: exactly one row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_message_sent(
                &mut tx,
                &MessageSent {
                    message_id: id.clone(),
                    conversation_id: "c".into(),
                    sender_id: "s".into(),
                    recipient_id: "r".into(),
                    kind: "TEXT".into(),
                    text: None,
                    first: false,
                    created_at: chrono::Utc::now(),
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(h.outbox_rows(MESSAGE_SENT, "messageId", &id).await, 1);
    }
}
