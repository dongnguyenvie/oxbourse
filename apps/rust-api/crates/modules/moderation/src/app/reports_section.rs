//! The "reports" block of a member's detail page.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;

use super::{FlagItem, UseCases};
use crate::domain::ReportSummary;

/// A report the member filed against someone else.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportMade {
    pub id: String,
    pub other_user_id: String,
    pub reasons: Vec<String>,
    pub status: String,
    pub resolution: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

/// The "reports" block: `reports` are against the member, `made` are the ones the member filed.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportsSectionView {
    pub reports: Vec<ReportSummary>,
    pub made: Vec<ReportMade>,
    pub flags: Vec<FlagItem>,
}

const SECTION_SHOWN: i64 = 50;

impl UseCases {
    /// The newest 50 reports by and against a member and the flags on them.
    pub async fn reports_section(&self, user_id: &str) -> Result<ReportsSectionView, AppError> {
        let reports = self
            .consumers
            .reports
            .reports_about(std::slice::from_ref(&user_id.to_owned()), SECTION_SHOWN)
            .await?;
        let made = self
            .consumers
            .reports
            .reports_by(self.db.conn(), user_id, SECTION_SHOWN)
            .await?
            .into_iter()
            .map(|r| ReportMade {
                id: r.id,
                other_user_id: r.reported_id,
                reasons: r.reasons,
                status: r.status,
                resolution: r.resolution,
                created_at: r.created_at,
                resolved_at: r.resolved_at,
            })
            .collect();
        let flags = self
            .consumers
            .flags
            .flags_of(self.db.conn(), user_id, SECTION_SHOWN)
            .await?;
        Ok(ReportsSectionView {
            reports,
            made,
            flags: self.flag_items(&flags).await?,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn reports_section_rules() {
        let h = Harness::new();
        let (me, other) = (h.user(), h.user());
        let mut against = Vec::new();
        for i in 0..52 {
            against.push(h.report(&other, &me, "OPEN", 100 - i).id);
        }
        let made = h.report(&me, &other, "OPEN", 3);
        h.report(&other, &other, "OPEN", 3);
        let mine = h.flag(&me, "AUTO_HIDDEN", "NORMAL", 4);
        h.flag(&other, "AUTO_HIDDEN", "NORMAL", 4);
        let v = h.cases.reports_section(&me).await.unwrap();
        assert_eq!(v.reports.len(), 50);
        assert_eq!(v.reports[0].id, against[51]);
        assert!(v.reports.iter().all(|r| r.reported_id == me));
        assert_eq!(v.made.len(), 1);
        assert_eq!(v.made[0].id, made.id);
        assert_eq!(v.made[0].other_user_id, other);
        assert_eq!(v.flags.len(), 1);
        assert_eq!(v.flags[0].id, mine.id);
        assert_eq!(v.flags[0].user_status.as_deref(), Some("ACTIVE"));
        let none = h.cases.reports_section(&h.user()).await.unwrap();
        assert!(none.reports.is_empty() && none.made.is_empty() && none.flags.is_empty());
    }
}
