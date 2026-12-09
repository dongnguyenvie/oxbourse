//! The report rows of the queues: a report with its target's numbers and its live claim
//! (MOD-13..15), and the helpers the report and flag operations share.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::paging::{self, PageInfo, PageInput};
use oxb_kernel_core::{AppError, Page};
use serde::{Deserialize, Serialize};

use super::audit::Entry;
use super::{Claim, Meta, UseCases};
use crate::domain::{ITEM_REPORT, OPEN_REPORT_STATUSES, ReportRow};

pub(super) const ENTITY_REPORT: &str = "Report";
pub(super) const ENTITY_USER_FLAG: &str = "UserFlag";
pub(super) const AUDIT_REPORT_RESOLVE: &str = "report.resolve";
pub(super) const AUDIT_FLAG_DISMISS: &str = "flag.dismiss";
pub(super) const AUDIT_EVIDENCE_VIEW: &str = "evidence.view";

/// Whether the report status still waits for a moderator.
pub(super) fn is_open(status: &str) -> bool {
    OPEN_REPORT_STATUSES.contains(&status)
}

/// A report in the queue (MOD-13..15).
#[derive(Debug, Clone, PartialEq)]
pub struct ReportItem {
    pub id: String,
    pub reporter_id: String,
    pub reported_id: String,
    pub reasons: Vec<String>,
    pub details: Option<String>,
    pub context: String,
    pub conversation_id: Option<String>,
    pub status: String,
    pub priority: String,
    pub low_trust: bool,
    pub resolution: Option<String>,
    pub resolved_by: Option<String>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub target_auto_hidden: bool,
    pub target_open_reports: i64,
    pub target_status: String,
    pub target_first_name: Option<String>,
    pub claim: Option<Claim>,
}

/// The cursor of the queues that sort on several columns (MOD-13): the row offset.
#[derive(Serialize, Deserialize)]
struct OffsetCursor {
    #[serde(rename = "O")]
    o: i64,
}

/// The row offset a page input starts at.
pub(super) fn offset_of(input: &PageInput) -> Result<i64, AppError> {
    match input.after() {
        None => Ok(0),
        Some(c) => Ok(paging::decode::<OffsetCursor>(c)?.o.max(0)),
    }
}

/// A page of `data`, the rows of which were fetched with limit `size + 1` at `offset`.
pub(super) fn offset_page<T>(
    data: Vec<T>,
    has_next: bool,
    input: &PageInput,
    offset: i64,
) -> Result<Page<T>, AppError> {
    let size = input.size() as i64;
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

impl UseCases {
    /// Renders reports for the queue: one batch each for the targets' stats, account states and
    /// the live claims.
    pub(super) async fn report_items(
        &self,
        rows: &[ReportRow],
    ) -> Result<Vec<ReportItem>, AppError> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let target_ids: Vec<String> = rows.iter().map(|r| r.reported_id.clone()).collect();
        let report_ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
        let stats = self
            .consumers
            .reports
            .target_stats(self.db.conn(), &target_ids)
            .await?;
        let states = self.consumers.accounts.states(&target_ids).await?;
        let mut claims: HashMap<String, Claim> = self
            .claims_for(self.db.conn(), ITEM_REPORT, &report_ids)
            .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let stat = stats.get(&r.reported_id).copied().unwrap_or_default();
                let state = states.get(&r.reported_id);
                ReportItem {
                    id: r.id.clone(),
                    reporter_id: r.reporter_id.clone(),
                    reported_id: r.reported_id.clone(),
                    reasons: r.reasons.clone(),
                    details: r.details.clone(),
                    context: r.context.clone(),
                    conversation_id: r.conversation_id.clone(),
                    status: r.status.clone(),
                    priority: r.priority.clone(),
                    low_trust: r.is_low_trust,
                    resolution: r.resolution.clone(),
                    resolved_by: r.resolved_by_id.clone(),
                    resolved_at: r.resolved_at,
                    created_at: r.created_at,
                    target_auto_hidden: stat.auto_hidden,
                    target_open_reports: stat.open_reports,
                    target_status: state.map_or_else(|| "UNKNOWN".to_owned(), |s| s.status.clone()),
                    target_first_name: state.and_then(|s| s.name.clone()),
                    claim: claims.remove(&r.id),
                }
            })
            .collect())
    }

    /// Writes an audit row in its own transaction; a failure is logged, the decision stands.
    pub(super) async fn record_quietly(&self, meta: &Meta, e: Entry<'_>) {
        let action = e.action.to_owned();
        let res = async {
            let mut tx = self.db.begin().await?;
            if let Err(err) = self.record(&mut tx, meta, e).await {
                let _ = tx.rollback().await;
                return Err(err);
            }
            tx.commit().await?;
            Ok::<(), AppError>(())
        }
        .await;
        if let Err(err) = res {
            tracing::error!(%action, error = %err, "moderation: recording an audit row failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, new_id};

    #[tokio::test]
    async fn report_items_rules() {
        let Some(h) = Harness::with_db() else { return };
        assert!(h.cases.report_items(&[]).await.unwrap().is_empty());
        let (reporter, target) = (h.user(), h.user());
        let staff = h.staffer("holder@example.test");
        let open = h.report(&reporter, &target, "OPEN", 10);
        h.report(&reporter, &target, "OPEN", 5);
        let gone = h.report(&reporter, &new_id(), "OPEN", 5);
        h.reports.hidden.lock().unwrap().insert(target.clone());
        h.cases
            .admin_claim_queue_item(&staff, "REPORT", &open.id)
            .await
            .unwrap();
        let rows = h.reports.rows.lock().unwrap().clone();
        let items = h.cases.report_items(&rows).await.unwrap();
        let first = items.iter().find(|i| i.id == open.id).unwrap();
        assert_eq!(first.target_status, "ACTIVE");
        assert_eq!(first.target_first_name.as_deref(), Some("Ann"));
        assert_eq!(first.target_open_reports, 2);
        assert!(first.target_auto_hidden);
        assert_eq!(
            first.claim.as_ref().unwrap().moderator_name,
            "holder@example.test"
        );
        assert!(!first.low_trust);
        // A purged target is UNKNOWN and has no name; the others carry no claim.
        let purged = items.iter().find(|i| i.id == gone.id).unwrap();
        assert_eq!(purged.target_status, "UNKNOWN");
        assert_eq!(purged.target_first_name, None);
        assert!(purged.claim.is_none());
        assert!(!purged.target_auto_hidden);
    }
}
