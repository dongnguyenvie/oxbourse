use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_safety_port::{AUTO_HIDDEN, AutoHidden};

use super::UseCases;

impl UseCases {
    /// Publishes `autoHidden` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_auto_hidden(
        &self,
        tx: &mut Tx<'_>,
        event: &AutoHidden,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, AUTO_HIDDEN, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    use oxb_mod_safety_port::{AUTO_HIDDEN, AutoHidden};

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn publish_auto_hidden_outbox() {
        let Some(h) = Harness::pg() else { return };
        let event = |id: &String| AutoHidden {
            user_id: id.clone(),
            reason: "reports".into(),
        };
        // rolled back with the transaction: no row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_auto_hidden(&mut tx, &event(&id))
            .await
            .unwrap();
        drop(tx);
        assert_eq!(h.outbox_rows(AUTO_HIDDEN, "userId", &id).await, 0);
        // committed with it: exactly one row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_auto_hidden(&mut tx, &event(&id))
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(h.outbox_rows(AUTO_HIDDEN, "userId", &id).await, 1);
    }
}
