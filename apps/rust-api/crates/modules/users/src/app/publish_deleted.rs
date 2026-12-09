use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_users_port::{DELETED, Deleted};

use super::UseCases;

impl UseCases {
    /// Publishes `deleted` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_deleted(&self, tx: &mut Tx<'_>, event: &Deleted) -> Result<(), AppError> {
        self.events
            .publish_json(tx, DELETED, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn publish_deleted_outbox() {
        use crate::app::testing::outbox_count;
        use oxb_kernel_core::ids;
        use oxb_mod_users_port::{DELETED, Deleted};
        let Some((h, db)) = crate::app::testing::Harness::pg() else {
            return;
        };
        let (kept, dropped) = (ids::new_string(), ids::new_string());
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_deleted(
                &mut tx,
                &Deleted {
                    user_id: kept.clone(),
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(outbox_count(&db, DELETED, &kept).await, 1);

        // The row rides the caller's transaction: a rollback takes it away.
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_deleted(
                &mut tx,
                &Deleted {
                    user_id: dropped.clone(),
                },
            )
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        assert_eq!(outbox_count(&db, DELETED, &dropped).await, 0);
    }
}
