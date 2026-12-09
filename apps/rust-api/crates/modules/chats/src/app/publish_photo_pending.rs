use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_chats_port::{PHOTO_PENDING, PhotoPending};

use super::UseCases;

impl UseCases {
    /// Publishes `photoPending` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_photo_pending(
        &self,
        tx: &mut Tx<'_>,
        event: &PhotoPending,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, PHOTO_PENDING, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_mod_chats_port::{PHOTO_PENDING, PhotoPending};

    #[tokio::test]
    async fn publish_photo_pending_outbox() {
        let Some(h) = Harness::pg() else { return };
        // rolled back with the transaction: no row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_photo_pending(
                &mut tx,
                &PhotoPending {
                    message_id: id.clone(),
                    sender_id: "s".into(),
                    storage_key: "k".into(),
                    bucket: "b".into(),
                },
            )
            .await
            .unwrap();
        drop(tx);
        assert_eq!(h.outbox_rows(PHOTO_PENDING, "messageId", &id).await, 0);
        // committed with it: exactly one row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_photo_pending(
                &mut tx,
                &PhotoPending {
                    message_id: id.clone(),
                    sender_id: "s".into(),
                    storage_key: "k".into(),
                    bucket: "b".into(),
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(h.outbox_rows(PHOTO_PENDING, "messageId", &id).await, 1);
    }
}
