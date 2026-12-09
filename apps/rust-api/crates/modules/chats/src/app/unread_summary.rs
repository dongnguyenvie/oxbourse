use std::collections::HashSet;

use oxb_kernel_core::AppError;

use super::{ChatsProvider, UnreadRow, UseCases};

/// The tab badges (CHA-20).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnreadCounts {
    /// Open conversations with at least one unread message.
    pub conversations: i64,
    /// Unread messages across open conversations (the client shows 99+).
    pub messages: i64,
}

/// Counts the rows of open senders that are not blocked.
pub fn unread_counts(
    rows: &[UnreadRow],
    open: &HashSet<String>,
    blocked: &HashSet<String>,
) -> UnreadCounts {
    let mut out = UnreadCounts::default();
    let mut seen = HashSet::new();
    for r in rows {
        if !open.contains(&r.sender_id) || blocked.contains(&r.sender_id) {
            continue;
        }
        out.messages += r.count;
        if seen.insert(r.conversation_id.as_str()) {
            out.conversations += 1;
        }
    }
    out
}

impl UseCases {
    /// CHA-20: the tab badges, and the NTF-5 push badge. Blocked senders drop out.
    pub async fn unread_summary(&self, user_id: &str) -> Result<UnreadCounts, AppError> {
        let rows = self.repo.unread_rows(self.db.conn(), user_id, None).await?;
        if rows.is_empty() {
            return Ok(UnreadCounts::default());
        }
        let senders: Vec<String> = rows.iter().map(|r| r.sender_id.clone()).collect();
        let cards = self.consumers.members.chat_members(&senders).await?;
        let open: HashSet<String> = cards
            .into_iter()
            .filter(|(_, c)| crate::domain::is_open(&c.status))
            .map(|(id, _)| id)
            .collect();
        let blocked = self
            .consumers
            .blocks
            .blocked_among(user_id, &senders)
            .await?;
        Ok(unread_counts(&rows, &open, &blocked))
    }
}

impl ChatsProvider {
    /// The member's unread rows per conversation and sender, before the open and blocked filters
    /// (`unread_counts`); the notifications adapter applies them with the users and safety reads.
    pub async fn unread_rows(&self, user_id: &str) -> Result<Vec<UnreadRow>, AppError> {
        Ok(self.repo.unread_rows(self.db.conn(), user_id, None).await?)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::UnreadRow;
    use crate::app::testing::Harness;
    use crate::app::unread_summary::unread_counts;
    use std::collections::HashSet;

    #[test]
    fn unread_counts_skip_closed_and_blocked_senders() {
        let row = |c: &str, s: &str, n| UnreadRow {
            conversation_id: c.into(),
            sender_id: s.into(),
            count: n,
        };
        let rows = [
            row("c1", "a", 2),
            row("c1", "a", 1),
            row("c2", "b", 4),
            row("c3", "z", 9),
        ];
        let open: HashSet<String> = ["a", "b"].map(String::from).into();
        let blocked: HashSet<String> = ["b"].map(String::from).into();
        let c = unread_counts(&rows, &open, &blocked);
        assert_eq!((c.conversations, c.messages), (1, 3));
    }

    #[tokio::test]
    async fn unread_summary_rules() {
        let h = Harness::new();
        let me = h.user();
        assert_eq!(h.cases.unread_summary(&me).await.unwrap().messages, 0);
        let (o1, o2, o3) = (h.user(), h.user(), h.user());
        let (c1, c2, c3) = (
            h.conversation_of(&me, &o1).await,
            h.conversation_of(&me, &o2).await,
            h.conversation_of(&me, &o3).await,
        );
        h.say(&c1, &o1, "a").await;
        let last = h.say(&c1, &o1, "b").await;
        h.say(&c2, &o2, "c").await;
        h.say(&c3, &o3, "d").await;
        h.say(&c3, &me, "own messages do not count").await;
        let s = h.cases.unread_summary(&me).await.unwrap();
        assert_eq!((s.conversations, s.messages), (3, 4));
        h.block(&o2);
        h.set_status(&o3, "DELETED");
        let s = h.cases.unread_summary(&me).await.unwrap();
        assert_eq!((s.conversations, s.messages), (1, 2));
        h.cases
            .mark_conversation_read(&me, &c1, &last.id)
            .await
            .unwrap();
        let s = h.cases.unread_summary(&me).await.unwrap();
        assert_eq!((s.conversations, s.messages), (0, 0));
    }
}
