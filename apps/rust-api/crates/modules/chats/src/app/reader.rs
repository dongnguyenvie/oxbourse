//! Shared reads: access to a conversation and the views.

use std::collections::HashMap;

use chrono::Duration as ChronoDuration;
use oxb_kernel_core::{AppError, ids};

use super::{Card, ConversationView, MemberSummary, MessageView, UseCases};
use crate::domain::errors::not_found;
use crate::domain::{ConversationRow, MEDIA_URL_TTL, Message, UNSEND_WINDOW, is_open};

/// What a member may do in a conversation.
#[derive(Debug, Clone)]
pub(crate) struct Access {
    pub conversation_id: String,
    pub me: String,
    pub other: String,
    pub last_message_id: Option<String>,
    pub other_last_read: Option<String>,
}

fn other_of(row: &ConversationRow, me: &str) -> String {
    if row.conversation.user_low_id == me {
        row.conversation.user_high_id.clone()
    } else {
        row.conversation.user_low_id.clone()
    }
}

impl UseCases {
    /// The conversation when it is open, the caller is a member, the other is open and not blocked;
    /// else `NOT_FOUND` whatever the cause (CHA-29).
    pub(crate) async fn access(
        &self,
        conversation_id: &str,
        user_id: &str,
    ) -> Result<Access, AppError> {
        if !ids::valid(conversation_id) {
            return Err(not_found());
        }
        let row = self
            .repo
            .conversation(self.db.conn(), conversation_id)
            .await?
            .ok_or_else(not_found)?;
        if row.conversation.closed_at.is_some()
            || (row.conversation.user_low_id != user_id && row.conversation.user_high_id != user_id)
        {
            return Err(not_found());
        }
        let other = other_of(&row, user_id);
        let cards = self
            .consumers
            .members
            .chat_members(std::slice::from_ref(&other))
            .await?;
        if !cards.get(&other).is_some_and(|c| is_open(&c.status)) {
            return Err(not_found());
        }
        let blocked = self
            .consumers
            .blocks
            .blocked_among(user_id, std::slice::from_ref(&other))
            .await?;
        if blocked.contains(&other) {
            return Err(not_found());
        }
        let other_last_read = row
            .members
            .iter()
            .find(|m| m.user_id == other)
            .and_then(|m| m.last_read_message_id.clone());
        Ok(Access {
            conversation_id: row.conversation.id,
            me: user_id.to_owned(),
            other,
            last_message_id: row.conversation.last_message_id,
            other_last_read,
        })
    }

    /// A message as `viewer` sees it. `other_last_read` is the other member's read mark.
    pub(crate) async fn message_view(
        &self,
        m: &Message,
        viewer: &str,
        other_last_read: Option<&str>,
    ) -> MessageView {
        let mine = m.sender_id == viewer;
        let unsent = m.unsent_at.is_some();
        let mut v = MessageView {
            id: m.id.clone(),
            conversation_id: m.conversation_id.clone(),
            sender_id: m.sender_id.clone(),
            kind: m.kind.clone(),
            text: None,
            photo_url: None,
            unsent_at: m.unsent_at,
            unsendable_until: None,
            mine,
            status: None,
            client_message_id: m.client_message_id.clone(),
            created_at: m.created_at,
        };
        if !unsent {
            v.text = m.text.clone();
            if let Some(file_id) = m.photo_file_id.as_deref() {
                v.photo_url = self
                    .consumers
                    .files
                    .read_url(file_id, MEDIA_URL_TTL)
                    .await
                    .filter(|u| !u.is_empty());
            }
        }
        if mine {
            if !unsent {
                v.unsendable_until = ChronoDuration::from_std(UNSEND_WINDOW)
                    .ok()
                    .map(|w| m.created_at + w);
            }
            v.status = Some(
                if m.photo_status.as_deref() == Some("PENDING") {
                    "SENDING"
                } else if other_last_read.is_some_and(|r| r >= m.id.as_str()) {
                    "READ"
                } else {
                    "SENT"
                }
                .to_owned(),
            );
        }
        v
    }

    /// The conversations as `viewer` sees them; one whose other member is not open or is blocked is
    /// left out.
    pub(crate) async fn conversation_views(
        &self,
        viewer: &str,
        rows: &[ConversationRow],
    ) -> Result<Vec<ConversationView>, AppError> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let others: Vec<String> = rows.iter().map(|r| other_of(r, viewer)).collect();
        let cards: HashMap<String, Card> = self.consumers.members.chat_members(&others).await?;
        let blocked = self.consumers.blocks.blocked_among(viewer, &others).await?;
        let photos = self.consumers.photos.first_photo_urls(&others).await?;
        let last_ids: Vec<String> = rows
            .iter()
            .filter_map(|r| r.conversation.last_message_id.clone())
            .collect();
        let lasts = self.repo.messages_by_id(self.db.conn(), &last_ids).await?;
        let conv_ids: Vec<String> = rows.iter().map(|r| r.conversation.id.clone()).collect();
        let mut unread: HashMap<String, i64> = HashMap::new();
        for u in self
            .repo
            .unread_rows(self.db.conn(), viewer, Some(&conv_ids))
            .await?
        {
            if cards.get(&u.sender_id).is_some_and(|c| is_open(&c.status)) {
                *unread.entry(u.conversation_id).or_insert(0) += u.count;
            }
        }
        let mut out = Vec::with_capacity(rows.len());
        for (row, other) in rows.iter().zip(&others) {
            let Some(card) = cards.get(other).filter(|c| is_open(&c.status)) else {
                continue;
            };
            if blocked.contains(other) {
                continue;
            }
            let other_last_read = row
                .members
                .iter()
                .find(|m| &m.user_id == other)
                .and_then(|m| m.last_read_message_id.clone());
            let last_message = match row
                .conversation
                .last_message_id
                .as_ref()
                .and_then(|id| lasts.get(id))
            {
                Some(m) => Some(
                    self.message_view(m, viewer, other_last_read.as_deref())
                        .await,
                ),
                None => None,
            };
            out.push(ConversationView {
                id: row.conversation.id.clone(),
                other_user_id: other.clone(),
                other: MemberSummary {
                    id: other.clone(),
                    name: card.first_name.clone(),
                    photo_url: photos.get(other).cloned(),
                },
                last_message,
                last_message_at: row.conversation.last_message_at,
                unread_count: unread.get(&row.conversation.id).copied().unwrap_or(0),
                other_last_read_message_id: other_last_read,
                created_at: row.conversation.created_at,
            });
        }
        Ok(out)
    }
}
