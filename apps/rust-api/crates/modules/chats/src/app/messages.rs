use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::PageInfo;

use super::{MessageQuery, MessageView, UseCases};

/// What `messages` takes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessagesInput {
    pub first: i64,
    /// Messages older than this id.
    pub before: Option<String>,
    /// Messages newer than this id.
    pub after: Option<String>,
}

/// Messages newest first with their cursors.
#[derive(Debug, Clone, PartialEq)]
pub struct MessagePage {
    pub data: Vec<MessageView>,
    pub page_info: PageInfo,
}

impl UseCases {
    /// CHA-23, CHA-15: messages newest first; `before` for history, `after` to catch up.
    pub async fn messages(
        &self,
        user_id: &str,
        conversation_id: &str,
        input: MessagesInput,
    ) -> Result<MessagePage, AppError> {
        let access = self.access(conversation_id, user_id).await?;
        let size = input.first.clamp(1, crate::domain::PAGE_SIZE_MAX);
        let before = input.before.filter(|b| !b.is_empty());
        let after = input.after.filter(|a| !a.is_empty());
        let mut rows = self
            .repo
            .list_messages(
                self.db.conn(),
                &MessageQuery {
                    conversation_id: access.conversation_id.clone(),
                    viewer_id: user_id.to_owned(),
                    before,
                    after: after.clone(),
                    limit: size + 1,
                },
            )
            .await?;
        let more = rows.len() as i64 > size;
        rows.truncate(size as usize);
        if after.is_some() {
            rows.reverse();
        }
        let mut data = Vec::with_capacity(rows.len());
        for m in &rows {
            data.push(
                self.message_view(m, user_id, access.other_last_read.as_deref())
                    .await,
            );
        }
        Ok(MessagePage {
            page_info: PageInfo {
                has_next_page: after.is_none() && more,
                has_previous_page: after.is_some() && more,
                start_cursor: data.first().map(|m| m.id.clone()),
                end_cursor: data.last().map(|m| m.id.clone()),
            },
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::app::MessagesInput;
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn messages_paging() {
        let h = Harness::new();
        let (a, b, cid) = h.pair().await;
        let mut sent = vec![];
        for i in 0..5 {
            sent.push(h.say(&cid, &a, &format!("m{i}")).await.id);
        }
        let input = |first, before: Option<&str>, after: Option<&str>| MessagesInput {
            first,
            before: before.map(Into::into),
            after: after.map(Into::into),
        };
        let p = h
            .cases
            .messages(&b, &cid, input(2, None, None))
            .await
            .unwrap();
        assert_eq!(
            p.data.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
            vec![sent[4].clone(), sent[3].clone()]
        );
        assert!(p.page_info.has_next_page && !p.page_info.has_previous_page);
        assert_eq!(p.page_info.start_cursor.as_deref(), Some(sent[4].as_str()));
        assert_eq!(p.page_info.end_cursor.as_deref(), Some(sent[3].as_str()));
        let older = h
            .cases
            .messages(&b, &cid, input(10, Some(&sent[3]), None))
            .await
            .unwrap();
        assert_eq!(older.data.len(), 3);
        assert_eq!(older.data[0].id, sent[2]);
        assert!(!older.page_info.has_next_page);
        let newer = h
            .cases
            .messages(&b, &cid, input(2, None, Some(&sent[0])))
            .await
            .unwrap();
        assert_eq!(newer.data.len(), 2);
        assert!(newer.page_info.has_previous_page && !newer.page_info.has_next_page);
        let one = h
            .cases
            .messages(&b, &cid, input(0, None, None))
            .await
            .unwrap();
        assert_eq!(one.data.len(), 1);
        assert!(one.data[0].status.is_none() && !one.data[0].mine);
        let mine = h
            .cases
            .messages(&a, &cid, input(1, None, None))
            .await
            .unwrap();
        assert_eq!(mine.data[0].status.as_deref(), Some("SENT"));
        h.close(&cid);
        assert_eq!(
            h.cases
                .messages(&b, &cid, input(2, None, None))
                .await
                .unwrap_err()
                .status(),
            404
        );
    }
}
