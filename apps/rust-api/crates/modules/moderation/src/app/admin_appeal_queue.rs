//! `adminAppealQueue` (MOD-84): the appeals of a status, pending oldest first. The cursor is a row
//! offset (MOD-13).

use oxb_kernel_core::paging::{self, PageInfo, PageInput};
use oxb_kernel_core::{AppError, Page};
use serde::{Deserialize, Serialize};

use super::UseCases;
use super::appeal_items::AppealItem;

#[derive(Serialize, Deserialize)]
struct OffsetCursor {
    #[serde(rename = "O")]
    o: i64,
}

impl UseCases {
    /// One page; an empty `status` is `PENDING`.
    pub async fn admin_appeal_queue(
        &self,
        status: &str,
        input: PageInput,
    ) -> Result<Page<AppealItem>, AppError> {
        let status = if status.is_empty() { "PENDING" } else { status };
        let offset = match input.after() {
            None => 0,
            Some(c) => paging::decode::<OffsetCursor>(c)?.o.max(0),
        };
        let size = input.size() as i64;
        let rows = self
            .repo
            .appeals_by_status(self.db.conn(), status, offset, size + 1)
            .await?;
        let has_next = rows.len() as i64 > size;
        let page_rows = &rows[..rows.len().min(size as usize)];
        let data = self.appeal_items(page_rows).await?;
        let start = (!data.is_empty())
            .then(|| paging::encode(&OffsetCursor { o: offset }))
            .transpose()?;
        let end = has_next
            .then(|| paging::encode(&OffsetCursor { o: offset + size }))
            .transpose()?;
        Ok(Page {
            data,
            page_info: PageInfo {
                has_next_page: has_next,
                has_previous_page: offset > 0,
                start_cursor: start,
                end_cursor: end,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::PageInput;
    use oxb_kernel_core::enums::ModerationActionType as T;

    use crate::app::Meta;
    use crate::app::appeal_items::AppealItem;
    use crate::app::testing::Harness;

    /// Every appeal of the status, paged `size` at a time, with the number of pages read. Other
    /// tests change the shared table while a walk runs (an offset cursor then skips a row), so a
    /// walk that misses one of `want` is read again.
    async fn all(
        h: &Harness,
        status: &str,
        size: i64,
        want: &[String],
    ) -> (Vec<AppealItem>, usize) {
        for _ in 0..20 {
            let (out, pages) = walk(h, status, size).await;
            if want.iter().all(|w| out.iter().any(|i| &i.id == w)) {
                return (out, pages);
            }
        }
        panic!("appeals {want:?} not found in {status}");
    }

    async fn walk(h: &Harness, status: &str, size: i64) -> (Vec<AppealItem>, usize) {
        let (mut out, mut after, mut pages) = (Vec::new(), None, 0);
        loop {
            let p = h
                .cases
                .admin_appeal_queue(
                    status,
                    PageInput {
                        first: size,
                        after: after.clone(),
                    },
                )
                .await
                .unwrap();
            pages += 1;
            assert_eq!(p.page_info.has_previous_page, after.is_some());
            out.extend(p.data);
            if !p.page_info.has_next_page {
                return (out, pages);
            }
            after = p.page_info.end_cursor;
        }
    }

    fn pos(items: &[AppealItem], id: &str) -> usize {
        items.iter().position(|i| i.id == id).unwrap()
    }

    #[tokio::test]
    async fn admin_appeal_queue_rules() {
        let Some(h) = Harness::with_db() else { return };
        let staff = h.staffer("staff@example.test");
        let mut ids = Vec::new();
        for _ in 0..3 {
            h.clock.advance(chrono::Duration::seconds(10));
            let user = h.user();
            let ban = h.act(&user, T::Ban, None).await;
            ids.push(h.appeal(&ban).await);
        }

        // Pending, oldest first; an empty status is PENDING; one row a page walks the same list.
        let (pending, _) = all(&h, "PENDING", 100, &ids).await;
        assert!(pending.iter().all(|i| i.status == "PENDING"));
        assert!(pos(&pending, &ids[0]) < pos(&pending, &ids[1]));
        assert!(pos(&pending, &ids[1]) < pos(&pending, &ids[2]));
        // The table is shared with other tests, so only the order of mine is compared.
        let (empty, _) = all(&h, "", 100, &ids).await;
        assert!(pos(&empty, &ids[0]) < pos(&empty, &ids[2]));
        let (single, pages) = all(&h, "PENDING", 1, &ids).await;
        assert!(pages >= 3);
        assert!(pos(&single, &ids[0]) < pos(&single, &ids[1]));
        assert!(pos(&single, &ids[1]) < pos(&single, &ids[2]));
        let item = &pending[pos(&pending, &ids[0])];
        assert_eq!(item.action.r#type, "BAN");
        assert_eq!(item.user_status.as_deref(), Some("BANNED"));

        // Decided: the newest appeal first, as the pending list reads from the oldest.
        for (n, i) in [1usize, 0, 2].iter().enumerate() {
            h.clock.advance(chrono::Duration::seconds(10 + n as i64));
            h.cases
                .admin_decide_ban_appeal(
                    &staff,
                    &ids[*i],
                    false,
                    "a long enough note",
                    &Meta::default(),
                )
                .await
                .unwrap();
        }
        let (upheld, _) = all(&h, "UPHELD", 100, &ids).await;
        assert!(pos(&upheld, &ids[2]) < pos(&upheld, &ids[1]));
        assert!(pos(&upheld, &ids[1]) < pos(&upheld, &ids[0]));
        assert!(upheld.iter().all(|i| i.status == "UPHELD"));
        let (pending, _) = walk(&h, "PENDING", 100).await;
        assert!(ids.iter().all(|i| !pending.iter().any(|p| &p.id == i)));

        let e = h
            .cases
            .admin_appeal_queue(
                "PENDING",
                PageInput {
                    first: 2,
                    after: Some("%%%".into()),
                },
            )
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "INVALID_CURSOR"));
    }
}
