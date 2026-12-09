//! `adminFlagQueue` (MOD-39): unresolved flags, urgent first, then oldest.

use oxb_kernel_core::paging::PageInput;
use oxb_kernel_core::{AppError, Page};

use super::reports::{offset_of, offset_page};
use super::{FlagItem, UseCases};

impl UseCases {
    /// One page; an empty `typ` is every type.
    pub async fn admin_flag_queue(
        &self,
        typ: &str,
        input: PageInput,
    ) -> Result<Page<FlagItem>, AppError> {
        let offset = offset_of(&input)?;
        let size = input.size();
        let rows = self
            .consumers
            .flags
            .flag_queue(self.db.conn(), typ, offset, input.fetch_limit() as i64)
            .await?;
        let has_next = rows.len() > size;
        let data = self.flag_items(&rows[..rows.len().min(size)]).await?;
        offset_page(data, has_next, &input, offset)
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::PageInput;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn admin_flag_queue_rules() {
        let h = Harness::new();
        let u = h.user();
        let old = h.flag(&u, "AUTO_HIDDEN", "NORMAL", 30);
        let new = h.flag(&u, "AUTO_HIDDEN", "NORMAL", 10);
        let urgent = h.flag(&u, "AUTO_HIDDEN", "URGENT", 1);
        let other = h.flag(&u, "LOW_TRUST", "NORMAL", 20);
        let all = h
            .cases
            .admin_flag_queue(
                "",
                PageInput {
                    first: 10,
                    after: None,
                },
            )
            .await
            .unwrap();
        let ids: Vec<_> = all.data.iter().map(|f| f.id.clone()).collect();
        assert_eq!(
            ids,
            vec![
                urgent.id.clone(),
                old.id.clone(),
                other.id.clone(),
                new.id.clone()
            ]
        );
        assert_eq!(all.data[0].user_name.as_deref(), Some("Ann"));
        assert_eq!(all.data[0].user_status.as_deref(), Some("ACTIVE"));
        assert!(!all.page_info.has_next_page);
        let typed = h
            .cases
            .admin_flag_queue(
                "LOW_TRUST",
                PageInput {
                    first: 10,
                    after: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(typed.data.len(), 1);
        assert_eq!(typed.data[0].id, other.id);
        // Offset paging: two rows, then the rest.
        let p1 = h
            .cases
            .admin_flag_queue(
                "",
                PageInput {
                    first: 2,
                    after: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(p1.data.len(), 2);
        assert!(p1.page_info.has_next_page);
        let p2 = h
            .cases
            .admin_flag_queue(
                "",
                PageInput {
                    first: 2,
                    after: p1.page_info.end_cursor.clone(),
                },
            )
            .await
            .unwrap();
        let ids2: Vec<_> = p2.data.iter().map(|f| f.id.clone()).collect();
        assert_eq!(ids2, vec![other.id.clone(), new.id.clone()]);
        assert!(!p2.page_info.has_next_page);
        assert!(p2.page_info.has_previous_page);
        let e = h
            .cases
            .admin_flag_queue(
                "",
                PageInput {
                    first: 2,
                    after: Some("%%%".into()),
                },
            )
            .await
            .unwrap_err();
        assert_eq!(e.code(), "INVALID_CURSOR");
    }
}
