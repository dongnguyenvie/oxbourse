//! A marketing campaign, its deliveries and the rules around them (MKT-7..13).

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{CampaignSegment, CampaignStatus};

/// Audit vocabulary of the campaigns.
pub const AUDIT_ENTITY_CAMPAIGN: &str = "Campaign";
pub const AUDIT_ACTION_CREATE: &str = "campaign.create";
pub const AUDIT_ACTION_UPDATE: &str = "campaign.update";
pub const AUDIT_ACTION_TEST_SEND: &str = "campaign.test_send";
pub const AUDIT_ACTION_SCHEDULE: &str = "campaign.schedule";
pub const AUDIT_ACTION_CANCEL: &str = "campaign.cancel";

/// Delivery statuses (table `campaign_deliveries`).
pub const DELIVERY_QUEUED: &str = "QUEUED";
pub const DELIVERY_SENT: &str = "SENT";
pub const DELIVERY_SKIPPED: &str = "SKIPPED";
pub const DELIVERY_FAILED: &str = "FAILED";

/// A marketing campaign (table `campaigns`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Campaign {
    pub id: String,
    pub name: String,
    pub segment: CampaignSegment,
    pub status: CampaignStatus,
    pub subject_en: String,
    pub subject_vi: String,
    pub preview_en: String,
    pub preview_vi: String,
    pub body_en: String,
    pub body_vi: String,
    pub cta_label_en: Option<String>,
    pub cta_label_vi: Option<String>,
    pub cta_url: Option<String>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub dispatch_job_id: Option<String>,
    pub recipient_count: i32,
    pub created_by_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// The counts of a campaign's deliveries (MKT-18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CampaignStats {
    pub recipients: i64,
    pub queued: i64,
    pub sent: i64,
    pub skipped: i64,
    pub failed: i64,
    pub opened: i64,
}

/// A campaign with its delivery counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignView {
    pub campaign: Campaign,
    pub stats: CampaignStats,
}

/// The whole content of a campaign (MKT-7): both locales, a plain text body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignContentRequest {
    pub name: String,
    pub segment: CampaignSegment,
    pub subject_en: String,
    pub subject_vi: String,
    pub preview_en: String,
    pub preview_vi: String,
    pub body_en: String,
    pub body_vi: String,
    pub cta_label_en: String,
    pub cta_label_vi: String,
    pub cta_url: String,
}

/// The input trimmed the way it is stored: text trimmed, an empty call to action is `NULL`.
impl CampaignContentRequest {
    pub fn trimmed(self) -> Self {
        let t = |s: String| s.trim().to_owned();
        Self {
            name: t(self.name),
            segment: self.segment,
            subject_en: t(self.subject_en),
            subject_vi: t(self.subject_vi),
            preview_en: t(self.preview_en),
            preview_vi: t(self.preview_vi),
            body_en: t(self.body_en),
            body_vi: t(self.body_vi),
            cta_label_en: t(self.cta_label_en),
            cta_label_vi: t(self.cta_label_vi),
            cta_url: t(self.cta_url),
        }
    }
}

/// `None` for a blank string.
pub fn blank(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// One email of a campaign to one member (table `campaign_deliveries`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub id: String,
    pub campaign_id: String,
    pub user_id: String,
    pub locale: String,
    pub status: String,
    pub message_id: Option<String>,
    pub sent_at: Option<DateTime<Utc>>,
    pub opened_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}
