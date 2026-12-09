//! What other modules read of chats: built from `Deps` alone so the adapters of safety and
//! notifications need no cycle (ENG-583).

use std::sync::Arc;

use oxb_infra_cache::Cache;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;

use super::Repository;
use crate::domain::{Conversation, Message, ordered_pair};

/// Conversation reads for safety (reports) and notifications (push suppression).
pub struct ChatsProvider {
    pub(super) repo: Arc<dyn Repository>,
    pub(super) db: Db,
    pub(super) cache: Arc<dyn Cache>,
}

impl ChatsProvider {
    pub fn new(repo: Arc<dyn Repository>, db: Db, cache: Arc<dyn Cache>) -> Self {
        Self { repo, db, cache }
    }

    /// The conversation, closed or not.
    pub async fn conversation(&self, id: &str) -> Result<Option<Conversation>, AppError> {
        if !oxb_kernel_core::ids::valid(id) {
            return Ok(None);
        }
        Ok(self
            .repo
            .conversation(self.db.conn(), id)
            .await?
            .map(|r| r.conversation))
    }

    /// Whether the two members share the conversation.
    pub async fn shared(&self, id: &str, a: &str, b: &str) -> Result<bool, AppError> {
        if !oxb_kernel_core::ids::valid(id) {
            return Ok(false);
        }
        Ok(self
            .repo
            .conversation(self.db.conn(), id)
            .await?
            .is_some_and(|r| {
                let c = &r.conversation;
                let (low, high) = ordered_pair(a, b);
                c.user_low_id == low && c.user_high_id == high
            }))
    }

    /// The conversation id of a pair.
    pub async fn of_pair(&self, a: &str, b: &str) -> Result<Option<String>, AppError> {
        if !oxb_kernel_core::ids::valid(a) || !oxb_kernel_core::ids::valid(b) {
            return Ok(None);
        }
        let (low, high) = ordered_pair(a, b);
        Ok(self
            .repo
            .conversation_id_of_pair(self.db.conn(), low, high)
            .await?)
    }

    /// The newest `limit` messages oldest first, and whether older ones exist.
    pub async fn last_messages(
        &self,
        id: &str,
        limit: i64,
    ) -> Result<(Vec<Message>, bool), AppError> {
        if !oxb_kernel_core::ids::valid(id) || limit < 1 {
            return Ok((Vec::new(), false));
        }
        let mut rows = self
            .repo
            .last_messages(self.db.conn(), id, limit + 1)
            .await?;
        let more = rows.len() as i64 > limit;
        rows.truncate(limit as usize);
        rows.reverse();
        Ok((rows, more))
    }
}
