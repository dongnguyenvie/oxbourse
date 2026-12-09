use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, ids};

use super::UseCases;
use crate::domain::errors::not_found;

/// A member's read position (CHA-17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadReceipt {
    pub conversation_id: String,
    pub user_id: String,
    pub last_read_message_id: Option<String>,
    pub last_read_at: Option<DateTime<Utc>>,
}

impl UseCases {
    /// CHA-17: moves the caller's read position forward only; both members' open apps get the
    /// receipt. `message_id` must be a message the caller sees, else `NOT_FOUND`.
    pub async fn mark_conversation_read(
        &self,
        user_id: &str,
        conversation_id: &str,
        message_id: &str,
    ) -> Result<ReadReceipt, AppError> {
        let access = self.access(conversation_id, user_id).await?;
        if !ids::valid(message_id)
            || !self
                .repo
                .visible_message(self.db.conn(), conversation_id, message_id, user_id)
                .await?
        {
            return Err(not_found());
        }
        let now = self.clock.now();
        let moved = self
            .repo
            .advance_read(self.db.conn(), conversation_id, user_id, message_id, now)
            .await?;
        let receipt = if moved {
            ReadReceipt {
                conversation_id: conversation_id.to_owned(),
                user_id: user_id.to_owned(),
                last_read_message_id: Some(message_id.to_owned()),
                last_read_at: Some(now),
            }
        } else {
            let current = self
                .repo
                .member(self.db.conn(), conversation_id, user_id)
                .await?
                .ok_or_else(not_found)?;
            ReadReceipt {
                conversation_id: current.conversation_id,
                user_id: current.user_id,
                last_read_message_id: current.last_read_message_id,
                last_read_at: current.last_read_at,
            }
        };
        if moved {
            for uid in [user_id, access.other.as_str()] {
                self.announcer.conversation_read(uid, &receipt).await;
            }
        }
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, Pushed};
    use oxb_kernel_core::ids;

    #[tokio::test]
    async fn mark_conversation_read_rules() {
        let h = Harness::new();
        let (a, b, cid) = h.pair().await;
        let (m1, m2) = (h.say(&cid, &a, "1").await, h.say(&cid, &a, "2").await);
        for id in [ids::new_string(), "x".to_owned()] {
            assert_eq!(
                h.cases
                    .mark_conversation_read(&b, &cid, &id)
                    .await
                    .unwrap_err()
                    .status(),
                404
            );
        }
        assert_eq!(
            h.cases
                .mark_conversation_read(&h.user(), &cid, &m1.id)
                .await
                .unwrap_err()
                .status(),
            404
        );
        let r = h
            .cases
            .mark_conversation_read(&b, &cid, &m2.id)
            .await
            .unwrap();
        assert_eq!(r.last_read_message_id.as_deref(), Some(m2.id.as_str()));
        assert!(r.last_read_at.is_some());
        let pushed = h.announcer.all();
        assert_eq!(pushed.len(), 2);
        assert!(matches!(&pushed[0], Pushed::Read(u, _) if *u == b));
        assert!(matches!(&pushed[1], Pushed::Read(u, _) if *u == a));
        h.announcer.clear();
        let back = h
            .cases
            .mark_conversation_read(&b, &cid, &m1.id)
            .await
            .unwrap();
        assert_eq!(back.last_read_message_id.as_deref(), Some(m2.id.as_str()));
        assert!(h.announcer.all().is_empty());
        let page = h
            .cases
            .messages(
                &a,
                &cid,
                crate::app::MessagesInput {
                    first: 5,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert!(
            page.data
                .iter()
                .all(|m| m.status.as_deref() == Some("READ"))
        );
        let p = h.photo(&cid, &a, "PENDING").await;
        assert_eq!(
            h.cases
                .mark_conversation_read(&b, &cid, &p.id)
                .await
                .unwrap_err()
                .status(),
            404
        );
    }
}
