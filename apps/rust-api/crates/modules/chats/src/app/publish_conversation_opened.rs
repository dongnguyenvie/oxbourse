use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_chats_port::{CONVERSATION_OPENED, ConversationOpened};

use super::UseCases;

impl UseCases {
    /// Publishes `conversationOpened` into the outbox on the caller's transaction (ENG-589).
    pub async fn publish_conversation_opened(
        &self,
        tx: &mut Tx<'_>,
        event: &ConversationOpened,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, CONVERSATION_OPENED, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_mod_chats_port::{CONVERSATION_OPENED, ConversationOpened};

    #[tokio::test]
    async fn publish_conversation_opened_outbox() {
        let Some(h) = Harness::pg() else { return };
        // rolled back with the transaction: no row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_conversation_opened(
                &mut tx,
                &ConversationOpened {
                    conversation_id: id.clone(),
                    opened_by: "u".into(),
                    member_id: "m".into(),
                },
            )
            .await
            .unwrap();
        drop(tx);
        assert_eq!(
            h.outbox_rows(CONVERSATION_OPENED, "conversationId", &id)
                .await,
            0
        );
        // committed with it: exactly one row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_conversation_opened(
                &mut tx,
                &ConversationOpened {
                    conversation_id: id.clone(),
                    opened_by: "u".into(),
                    member_id: "m".into(),
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(
            h.outbox_rows(CONVERSATION_OPENED, "conversationId", &id)
                .await,
            1
        );
    }
}
