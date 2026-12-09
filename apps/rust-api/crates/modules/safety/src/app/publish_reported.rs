use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_safety_port::{REPORTED, Reported};

use super::UseCases;

impl UseCases {
    /// Publishes `reported` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_reported(
        &self,
        tx: &mut Tx<'_>,
        event: &Reported,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, REPORTED, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    use oxb_mod_safety_port::{REPORTED, Reported};

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn publish_reported_outbox() {
        let Some(h) = Harness::pg() else { return };
        let event = |id: &String| Reported {
            report_id: id.clone(),
            reporter_id: "r".into(),
            reported_id: "t".into(),
            reasons: vec!["SPAM_SCAM".into()],
            context: "PROFILE".into(),
            priority: "NORMAL".into(),
        };
        // rolled back with the transaction: no row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_reported(&mut tx, &event(&id))
            .await
            .unwrap();
        drop(tx);
        assert_eq!(h.outbox_rows(REPORTED, "reportId", &id).await, 0);
        // committed with it: exactly one row
        let id = oxb_kernel_core::ids::new_string();
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_reported(&mut tx, &event(&id))
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(h.outbox_rows(REPORTED, "reportId", &id).await, 1);
    }
}
