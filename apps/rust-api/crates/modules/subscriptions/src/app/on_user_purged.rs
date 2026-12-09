//! `users.purged` (ACC-61): the purge removes the member's entitlements and store transactions.

use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;

impl UseCases {
    /// The listener.
    pub async fn on_user_purged(&self, user_id: &str) -> JobResult {
        let retry = |e: oxb_kernel_db::DbError| JobError::Retry(e.to_string());
        let mut tx = self.db.begin().await.map_err(retry)?;
        if let Err(e) = self.repo.purge(tx.conn(), user_id).await {
            let _ = tx.rollback().await;
            return Err(retry(e));
        }
        tx.commit().await.map_err(retry)?;
        self.ent.invalidate(user_id).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use oxb_infra_cache::Cache;
    use oxb_kernel_core::enums::SubscriptionTier;

    use crate::app::testing::*;

    #[tokio::test]
    async fn on_user_purged() {
        let Some(h) = Harness::with_db() else { return };
        let (u, keep) = (h.user(), h.user());
        let in_a_day = h.now() + chrono::Duration::days(1);
        h.seed(&u, "APP_STORE", "o1", "ACTIVE", in_a_day);
        h.seed(&keep, "APP_STORE", "o2", "ACTIVE", in_a_day);
        assert_eq!(
            h.ent.plan_of(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Premium
        );
        let cached = format!("entitlements:{u}");
        assert!(h.cache.get(&cached).await.unwrap().is_some());
        h.cases.on_user_purged(&u).await.unwrap();
        assert!(h.repo.ents_of(&u).is_empty());
        assert!(h.repo.tx_of("APP_STORE", "o1").is_none());
        assert!(h.cache.get(&cached).await.unwrap().is_none());
        // Other members are untouched.
        assert_eq!(h.repo.ents_of(&keep).len(), 1);
        assert!(h.repo.tx_of("APP_STORE", "o2").is_some());
        // A purge of a member with nothing is fine.
        h.cases.on_user_purged(&new_id()).await.unwrap();
    }
}
