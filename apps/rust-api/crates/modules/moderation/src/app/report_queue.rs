//! `adminReportQueue` (MOD-31): auto-hidden targets first, then urgent, then the target's open
//! reports, low-trust last, oldest first.

use oxb_kernel_core::paging::PageInput;
use oxb_kernel_core::{AppError, Page};

use super::reports::{offset_of, offset_page};
use super::{ReportItem, UseCases};
use crate::domain::OPEN_REPORT_STATUSES;

impl UseCases {
    /// One page; an empty `status` means open (OPEN and IN_REVIEW).
    pub async fn admin_report_queue(
        &self,
        status: &str,
        reason: &str,
        input: PageInput,
    ) -> Result<Page<ReportItem>, AppError> {
        let offset = offset_of(&input)?;
        let size = input.size();
        let statuses: Vec<String> = if status.is_empty() {
            OPEN_REPORT_STATUSES
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        } else {
            vec![status.to_owned()]
        };
        let rows = self
            .consumers
            .reports
            .report_queue(
                self.db.conn(),
                &statuses,
                reason,
                offset,
                input.fetch_limit() as i64,
            )
            .await?;
        let has_next = rows.len() > size;
        let data = self.report_items(&rows[..rows.len().min(size)]).await?;
        offset_page(data, has_next, &input, offset)
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::PageInput;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn admin_report_queue_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (reporter, target) = (h.user(), h.user());
        let a = h.report(&reporter, &target, "OPEN", 30);
        let b = h.report(&reporter, &target, "IN_REVIEW", 20);
        let c = h.report(&reporter, &target, "OPEN", 10);
        h.report(&reporter, &target, "RESOLVED", 5);
        let page = |first, after| PageInput { first, after };
        // No status means open.
        let open = h
            .cases
            .admin_report_queue("", "", page(10, None))
            .await
            .unwrap();
        let ids: Vec<_> = open.data.iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, vec![a.id.clone(), b.id.clone(), c.id.clone()]);
        assert_eq!(open.data[0].target_first_name.as_deref(), Some("Ann"));
        assert_eq!(open.data[0].target_open_reports, 3);
        // Status and reason filters.
        let done = h
            .cases
            .admin_report_queue("RESOLVED", "", page(10, None))
            .await
            .unwrap();
        assert_eq!(done.data.len(), 1);
        assert!(
            h.cases
                .admin_report_queue("", "ABUSE", page(10, None))
                .await
                .unwrap()
                .data
                .is_empty()
        );
        h.reports.rows.lock().unwrap()[1].reasons = vec!["ABUSE".into()];
        let abuse = h
            .cases
            .admin_report_queue("", "ABUSE", page(10, None))
            .await
            .unwrap();
        assert_eq!(abuse.data.len(), 1);
        assert_eq!(abuse.data[0].id, b.id);
        // Offset cursor paging.
        let p1 = h
            .cases
            .admin_report_queue("", "", page(2, None))
            .await
            .unwrap();
        assert_eq!(p1.data.len(), 2);
        assert!(p1.page_info.has_next_page);
        let p2 = h
            .cases
            .admin_report_queue("", "", page(2, p1.page_info.end_cursor.clone()))
            .await
            .unwrap();
        assert_eq!(p2.data.len(), 1);
        assert_eq!(p2.data[0].id, c.id);
        assert!(!p2.page_info.has_next_page);
        assert!(p2.page_info.has_previous_page);
        let e = h
            .cases
            .admin_report_queue("", "", page(2, Some("%%%".into())))
            .await
            .unwrap_err();
        assert_eq!(e.code(), "INVALID_CURSOR");
    }
}
