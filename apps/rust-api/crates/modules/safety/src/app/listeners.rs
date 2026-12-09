//! The listeners of the module.

use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;

impl UseCases {
    /// `users.purged` (P2.7 / ACC-61): the member's blocks go with the account. Reports and
    /// evidence stay for moderation. Idempotent (ENG-474).
    pub async fn on_user_purged(&self, user_id: &str) -> JobResult {
        self.core
            .repo()
            .delete_blocks_of(self.db.conn(), user_id)
            .await
            .map_err(|e| JobError::retry(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, new_id};
    use crate::domain::Block;

    fn block(h: &Harness, a: &str, b: &str) {
        h.repo.blocks.lock().unwrap().push(Block {
            id: new_id(),
            blocker_id: a.to_owned(),
            blocked_id: b.to_owned(),
            created_at: *h.clock.0.lock().unwrap(),
        });
    }

    #[tokio::test]
    async fn purge_member() {
        let h = Harness::new();
        let (gone, a, b, c) = (new_id(), new_id(), new_id(), new_id());
        block(&h, &gone, &a);
        block(&h, &b, &gone);
        block(&h, &b, &c);
        h.cases.on_user_purged(&gone).await.unwrap();
        let left = h.repo.blocks.lock().unwrap().clone();
        assert_eq!(left.len(), 1);
        assert_eq!((&*left[0].blocker_id, &*left[0].blocked_id), (&*b, &*c));
        // a redelivery changes nothing
        h.cases.on_user_purged(&gone).await.unwrap();
        assert_eq!(h.repo.blocks.lock().unwrap().len(), 1);
        h.cases.on_user_purged(&new_id()).await.unwrap();
        assert_eq!(h.repo.blocks.lock().unwrap().len(), 1);
    }
}
