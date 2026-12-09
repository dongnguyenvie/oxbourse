//! `blockUser` (SAF-1..7): idempotent; chats reads the block through the conversation gate
//! (CHA-123).

use oxb_kernel_core::{AppError, ids};
use oxb_mod_safety_port::Blocked;

use super::UseCases;
use crate::domain::{Block, errors};

impl UseCases {
    /// Blocks `blocked_id` for `blocker_id`.
    pub async fn block_user(&self, blocker_id: &str, blocked_id: &str) -> Result<(), AppError> {
        if !ids::valid(blocked_id) {
            return Err(errors::not_found());
        }
        self.assert_target(blocker_id, blocked_id).await?;
        let mut tx = self.db.begin().await?;
        let created = self
            .core
            .repo()
            .create_block(
                tx.conn(),
                &Block {
                    id: ids::new_string(),
                    blocker_id: blocker_id.to_owned(),
                    blocked_id: blocked_id.to_owned(),
                    created_at: self.clock.now(),
                },
            )
            .await?;
        self.publish_new_block(&mut tx, blocker_id, blocked_id, created)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// SAF-7: not yourself, and a member account that still exists.
    pub(super) async fn assert_target(
        &self,
        actor_id: &str,
        target_id: &str,
    ) -> Result<(), AppError> {
        if actor_id == target_id {
            return Err(errors::invalid_target());
        }
        if !self.consumers.members.exists(target_id).await? {
            return Err(errors::not_found());
        }
        Ok(())
    }

    /// Tells listeners about a new block row, in the transaction that made it.
    pub(super) async fn publish_new_block(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        blocker_id: &str,
        blocked_id: &str,
        created: bool,
    ) -> Result<(), AppError> {
        if !created {
            return Ok(());
        }
        self.publish_blocked(
            tx,
            &Blocked {
                blocker_id: blocker_id.to_owned(),
                blocked_id: blocked_id.to_owned(),
            },
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, new_id};

    #[tokio::test]
    async fn block_user_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (me, other) = (h.member(), h.member());
        let code = |e: oxb_kernel_core::AppError| (e.status(), e.code());
        let e = h.cases.block_user(&me, &me).await.unwrap_err();
        assert_eq!(code(e), (400, "INVALID_TARGET"));
        for bad in ["nope".to_owned(), new_id()] {
            let e = h.cases.block_user(&me, &bad).await.unwrap_err();
            assert_eq!(code(e), (404, "NOT_FOUND"), "{bad}");
        }
        assert!(h.repo.blocks.lock().unwrap().is_empty());
        assert!(h.events.topics().is_empty());

        h.cases.block_user(&me, &other).await.unwrap();
        h.cases.block_user(&me, &other).await.unwrap();
        let rows = h.repo.blocks.lock().unwrap().clone();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (&*rows[0].blocker_id, &*rows[0].blocked_id),
            (&*me, &*other)
        );
        assert_eq!(rows[0].created_at, *h.clock.0.lock().unwrap());
        // one safety.blocked for the new row, none for the repeat
        let events = h.events.0.lock().unwrap().clone();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, "safety.blocked");
        assert_eq!(events[0].1["blockerId"], me);
        assert_eq!(events[0].1["blockedId"], other);
        // either way counts as a block
        assert!(h.cases.core.is_blocked(&other, &me).await.unwrap());
    }
}
