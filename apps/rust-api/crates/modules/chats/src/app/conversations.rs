use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};

use super::{ConversationView, UseCases};
use crate::domain::errors::not_found;

/// The keyset of the list.
#[derive(Debug, Serialize, Deserialize)]
struct Cursor {
    #[serde(rename = "At")]
    at: DateTime<Utc>,
    #[serde(rename = "ID")]
    id: String,
}

impl UseCases {
    /// CHA-21..23: the open conversations with a message, latest first. A bad cursor is
    /// `NOT_FOUND`.
    pub async fn conversations(
        &self,
        user_id: &str,
        input: PageInput,
    ) -> Result<Page<ConversationView>, AppError> {
        let after = match input.after() {
            None => None,
            Some(c) => {
                let c: Cursor = paging::decode(c).map_err(|_| not_found())?;
                if c.id.is_empty() || c.at.timestamp() <= -62_000_000_000 {
                    return Err(not_found());
                }
                Some((c.at, c.id))
            }
        };
        let rows = self
            .repo
            .list_conversations(self.db.conn(), user_id, after, input.fetch_limit() as i64)
            .await?;
        let page = paging::build(rows, &input, |r| Cursor {
            at: r.conversation.last_message_at.unwrap_or_default(),
            id: r.conversation.id.clone(),
        })?;
        let data = self.conversation_views(user_id, &page.data).await?;
        Ok(Page {
            data,
            page_info: page.page_info,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_kernel_core::paging::PageInput;

    fn input(first: i64, after: Option<String>) -> PageInput {
        PageInput { first, after }
    }

    #[tokio::test]
    async fn conversations_rules() {
        let h = Harness::new();
        let me = h.user();
        let mut cids = vec![];
        for _ in 0..3 {
            let other = h.user();
            let cid = h.conversation_of(&me, &other).await;
            h.clock.advance(std::time::Duration::from_secs(1));
            h.say(&cid, &other, "hi").await;
            cids.push((cid, other));
        }
        // a conversation without a message is not listed (CHA-21)
        let quiet = h.user();
        h.conversation_of(&me, &quiet).await;

        let p1 = h.cases.conversations(&me, input(2, None)).await.unwrap();
        assert_eq!(
            p1.data.iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
            vec![cids[2].0.clone(), cids[1].0.clone()],
            "latest activity first"
        );
        assert!(p1.page_info.has_next_page);
        assert_eq!(p1.data[0].unread_count, 1);
        let p2 = h
            .cases
            .conversations(&me, input(2, p1.page_info.end_cursor.clone()))
            .await
            .unwrap();
        assert_eq!(p2.data.len(), 1);
        assert_eq!(p2.data[0].id, cids[0].0);
        assert!(!p2.page_info.has_next_page);

        h.block(&cids[2].1);
        h.set_status(&cids[1].1, "DELETED");
        let rest = h.cases.conversations(&me, input(10, None)).await.unwrap();
        assert_eq!(rest.data.len(), 1);
        assert_eq!(rest.data[0].id, cids[0].0);

        let err = h
            .cases
            .conversations(&me, input(2, Some("%%%".into())))
            .await
            .unwrap_err();
        assert_eq!(err.status(), 404);
    }
}
