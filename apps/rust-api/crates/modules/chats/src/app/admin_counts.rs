use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError};

use super::ChatsProvider;

/// The chat activity of a member for the admin console.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChatStats {
    pub messages_sent: i64,
    pub open_conversations: i64,
    pub closed_conversations: i64,
}

/// What the admin counts need from storage.
#[async_trait]
pub trait CountsStore: Send + Sync {
    /// The messages created in `[start, end)`.
    async fn count_messages(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<i64, DbError>;
    /// The conversations whose first message is in `[start, end)`.
    async fn count_first_messages(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<i64, DbError>;
    /// The chat activity of a member.
    async fn chat_stats(&self, conn: Conn<'_>, user_id: &str) -> Result<ChatStats, DbError>;
}

impl ChatsProvider {
    /// The MESSAGES metric (ADM-40): messages created in `[start, end)`.
    pub async fn messages_between(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<i64, AppError> {
        Ok(self.repo.count_messages(self.db.conn(), start, end).await?)
    }

    /// The FIRST_MESSAGES metric (ADM-40): conversations whose first message is in `[start, end)`.
    pub async fn first_messages_between(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<i64, AppError> {
        Ok(self
            .repo
            .count_first_messages(self.db.conn(), start, end)
            .await?)
    }

    /// The "chat" section of a member's admin page.
    pub async fn stats(&self, user_id: &str) -> Result<ChatStats, AppError> {
        Ok(self.repo.chat_stats(self.db.conn(), user_id).await?)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use chrono::{Duration, TimeZone, Utc};

    #[tokio::test]
    async fn admin_counts_queries() {
        let Some(h) = Harness::pg() else { return };
        // a window of its own, so other rows of the database do not count
        let secs = Utc::now().timestamp_subsec_nanos() as i64 % 5_000_000;
        let base = Utc.with_ymd_and_hms(1980, 1, 1, 0, 0, 0).unwrap() + Duration::seconds(secs * 2);
        let (start, end) = (base, base + Duration::hours(1));
        let (lo, hi, c1) = h.pg_pair().await;
        let (_, _, c2) = h.pg_pair().await;
        // c1: first message before the window, two inside; c2: first message inside
        h.pg_say(&c1, &lo, "TEXT", start - Duration::minutes(1))
            .await;
        h.pg_say(&c1, &hi, "TEXT", start).await;
        h.pg_say(&c1, &lo, "TEXT", end - Duration::minutes(1)).await;
        let c2_sender = ids_of(&h, &c2).await;
        h.pg_say(&c2, &c2_sender, "TEXT", start + Duration::minutes(5))
            .await;
        // the end is exclusive
        h.pg_say(&c2, &c2_sender, "TEXT", end).await;
        let p = h.provider_pg();
        assert_eq!(p.messages_between(start, end).await.unwrap(), 3);
        assert_eq!(p.first_messages_between(start, end).await.unwrap(), 1);
        assert_eq!(
            p.first_messages_between(start - Duration::hours(1), start)
                .await
                .unwrap(),
            1
        );
        // a member's activity: messages sent, open and closed conversations
        let (_, _, c3) = h.pg_pair_with(&lo).await;
        crate::infra::testsql::close_now(&h.db, &c3).await;
        let s = p.stats(&lo).await.unwrap();
        assert_eq!(
            (
                s.messages_sent,
                s.open_conversations,
                s.closed_conversations
            ),
            (2, 1, 1)
        );
        assert_eq!(
            p.stats(&crate::app::testing::new_id())
                .await
                .unwrap()
                .messages_sent,
            0
        );
    }

    async fn ids_of(h: &Harness, cid: &str) -> String {
        let row = crate::app::Repository::conversation(&crate::infra::PgChats, h.db.conn(), cid)
            .await
            .unwrap()
            .unwrap();
        row.conversation.user_low_id
    }
}
