//! `oxb_mod_notifications` consumes the conversations of the chats module (ENG-583).

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_chats::{Blocks, ChatsProvider, Members, unread_counts};
use oxb_mod_notifications::Chats;

use super::{ChatsSafety, ChatsUsers};

/// The conversation, viewing and unread reads of the chats provider; the unread count drops closed
/// and blocked senders with the users and safety reads, as the chats summary does (CHA-20).
pub struct NotificationsChats {
    chats: Arc<ChatsProvider>,
    members: ChatsUsers,
    blocks: ChatsSafety,
}

impl NotificationsChats {
    pub fn new(deps: &Deps) -> Self {
        Self {
            chats: oxb_mod_chats::provider(deps),
            members: ChatsUsers::new(deps),
            blocks: ChatsSafety::new(deps),
        }
    }
}

#[async_trait]
impl Chats for NotificationsChats {
    async fn conversation_open(&self, conversation_id: &str) -> Result<Option<bool>, AppError> {
        Ok(self
            .chats
            .conversation(conversation_id)
            .await?
            .map(|c| c.closed_at.is_none()))
    }

    async fn is_viewing(&self, user_id: &str, conversation_id: &str) -> bool {
        self.chats.is_viewing(user_id, conversation_id).await
    }

    async fn unread_messages(&self, user_id: &str) -> Result<i64, AppError> {
        let rows = self.chats.unread_rows(user_id).await?;
        if rows.is_empty() {
            return Ok(0);
        }
        let senders: Vec<String> = rows.iter().map(|r| r.sender_id.clone()).collect();
        let open: HashSet<String> = self
            .members
            .chat_members(&senders)
            .await?
            .into_iter()
            .filter(|(_, c)| matches!(c.status.as_str(), "ACTIVE" | "PAUSED" | "HIDDEN"))
            .map(|(id, _)| id)
            .collect();
        let blocked = self.blocks.blocked_among(user_id, &senders).await?;
        Ok(unread_counts(&rows, &open, &blocked).messages)
    }
}
