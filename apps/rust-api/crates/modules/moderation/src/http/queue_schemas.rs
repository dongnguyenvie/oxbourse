//! DTOs of the staff queues: claims, reports, flags and the case page (MOD-12..15, MOD-39, MOD-92).

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{ModerationActionType, ReportDecision};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use super::schemas::{ActionBody, ReportStatusChoice};
use crate::app::{
    Claim, Evidence, EvidencePhoto, FlagItem, QueueCountsView, ReportDetail, ReportItem,
    ReportMade, ReportsSectionView, StatusCount,
};
use crate::domain::ReportSummary;

// `QueueItemType` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum QueueItemTypeChoice {
    #[serde(rename = "REPORT")]
    Report,
}

impl QueueItemTypeChoice {
    pub fn as_str(self) -> &'static str {
        "REPORT"
    }
}

// The body of `adminClaimQueueItem` and `adminReleaseQueueItem`.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = ClaimInputBody)]
#[serde(deny_unknown_fields)]
pub struct ClaimInputBody {
    #[schema(inline)]
    pub r#type: QueueItemTypeChoice,
    #[schema(format = Uuid)]
    pub id: String,
}

// A moderator's hold on a queue item (MOD-12).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Claim)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClaimBody {
    #[schema(inline)]
    item_type: QueueItemTypeChoice,
    item_id: String,
    moderator_id: String,
    /// The staff account's email: admin accounts carry no name
    moderator_name: String,
    claimed_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

impl From<Claim> for ClaimBody {
    fn from(c: Claim) -> Self {
        Self {
            item_type: QueueItemTypeChoice::Report,
            item_id: c.item_id,
            moderator_id: c.moderator_id,
            moderator_name: c.moderator_name,
            claimed_at: c.claimed_at,
            expires_at: c.expires_at,
        }
    }
}

// The body of `adminClaimQueueItem`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ClaimOutput)]
#[serde(deny_unknown_fields)]
pub struct ClaimOutputBody {
    pub claim: ClaimBody,
}

// `ReportContext` on the wire.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ReportContextChoice {
    #[serde(rename = "PROFILE")]
    Profile,
    #[serde(rename = "CHAT")]
    Chat,
}

// `ModerationPriority` on the wire.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum PriorityChoice {
    #[serde(rename = "NORMAL")]
    Normal,
    #[serde(rename = "URGENT")]
    Urgent,
}

impl PriorityChoice {
    fn of(s: &str) -> Self {
        if s == "URGENT" {
            Self::Urgent
        } else {
            Self::Normal
        }
    }
}

// A report in the queue (MOD-13..15).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ReportItem)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportItemBody {
    id: String,
    reporter_id: String,
    reported_id: String,
    #[schema(nullable = true)]
    reasons: Vec<String>,
    #[schema(required = true)]
    details: Option<String>,
    #[schema(inline)]
    context: ReportContextChoice,
    #[schema(required = true)]
    conversation_id: Option<String>,
    #[schema(inline)]
    status: ReportStatusChoice,
    #[schema(inline)]
    priority: PriorityChoice,
    low_trust: bool,
    #[schema(required = true)]
    resolution: Option<String>,
    #[schema(required = true)]
    resolved_by: Option<String>,
    #[schema(required = true)]
    resolved_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    target_auto_hidden: bool,
    #[schema(format = Int64)]
    target_open_reports: i64,
    target_status: String,
    #[schema(required = true)]
    target_first_name: Option<String>,
    #[schema(required = true, nullable = false)]
    claim: Option<ClaimBody>,
}

impl From<ReportItem> for ReportItemBody {
    fn from(r: ReportItem) -> Self {
        Self {
            id: r.id,
            reporter_id: r.reporter_id,
            reported_id: r.reported_id,
            reasons: r.reasons,
            details: r.details,
            context: if r.context == "CHAT" {
                ReportContextChoice::Chat
            } else {
                ReportContextChoice::Profile
            },
            conversation_id: r.conversation_id,
            status: ReportStatusChoice::of(&r.status),
            priority: PriorityChoice::of(&r.priority),
            low_trust: r.low_trust,
            resolution: r.resolution,
            resolved_by: r.resolved_by,
            resolved_at: r.resolved_at,
            created_at: r.created_at,
            target_auto_hidden: r.target_auto_hidden,
            target_open_reports: r.target_open_reports,
            target_status: r.target_status,
            target_first_name: r.target_first_name,
            claim: r.claim.map(Into::into),
        }
    }
}

// The body of `adminResolveReport`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ReportItemOutput)]
#[serde(deny_unknown_fields)]
pub struct ReportItemOutputBody {
    pub report: ReportItemBody,
}

// A signed image of an evidence snapshot.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = EvidencePhoto)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidencePhotoBody {
    #[schema(required = true)]
    photo_id: Option<String>,
    url: String,
}

impl From<EvidencePhoto> for EvidencePhotoBody {
    fn from(p: EvidencePhoto) -> Self {
        Self {
            photo_id: p.photo_id,
            url: p.url,
        }
    }
}

// One snapshot of a report; the chat part needs evidence:read (MOD-34).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Evidence)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceBody {
    id: String,
    #[schema(value_type = Value, required = true)]
    profile_snapshot: Option<Value>,
    #[schema(value_type = Value, required = true)]
    chat_snapshot: Option<Value>,
    #[schema(nullable = true)]
    photos: Vec<EvidencePhotoBody>,
    #[schema(nullable = true)]
    chat_photos: Vec<EvidencePhotoBody>,
    #[schema(nullable = true)]
    chat_voices: Vec<EvidencePhotoBody>,
    created_at: DateTime<Utc>,
}

impl From<Evidence> for EvidenceBody {
    fn from(e: Evidence) -> Self {
        Self {
            id: e.id,
            profile_snapshot: e.profile_snapshot,
            chat_snapshot: e.chat_snapshot,
            photos: e.photos.into_iter().map(Into::into).collect(),
            chat_photos: e.chat_photos.into_iter().map(Into::into).collect(),
            chat_voices: e.chat_voices.into_iter().map(Into::into).collect(),
            created_at: e.created_at,
        }
    }
}

// A report with its evidence, the target's other reports and sanctions (MOD-14).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ReportDetail)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportDetailBody {
    id: String,
    reporter_id: String,
    reported_id: String,
    #[schema(nullable = true)]
    reasons: Vec<String>,
    #[schema(required = true)]
    details: Option<String>,
    #[schema(inline)]
    context: ReportContextChoice,
    #[schema(required = true)]
    conversation_id: Option<String>,
    #[schema(inline)]
    status: ReportStatusChoice,
    #[schema(inline)]
    priority: PriorityChoice,
    low_trust: bool,
    #[schema(required = true)]
    resolution: Option<String>,
    #[schema(required = true)]
    resolved_by: Option<String>,
    #[schema(required = true)]
    resolved_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    target_auto_hidden: bool,
    #[schema(format = Int64)]
    target_open_reports: i64,
    target_status: String,
    #[schema(required = true)]
    target_first_name: Option<String>,
    #[schema(required = true, nullable = false)]
    claim: Option<ClaimBody>,
    #[schema(required = true)]
    reporter_first_name: Option<String>,
    #[schema(nullable = true)]
    evidence: Vec<EvidenceBody>,
    #[schema(nullable = true)]
    target_reports: Vec<ReportItemBody>,
    #[schema(nullable = true)]
    target_actions: Vec<ActionBody>,
}

// The case page is a flat object on the wire, so no `allOf`.
impl From<ReportDetail> for ReportDetailBody {
    fn from(d: ReportDetail) -> Self {
        let r = ReportItemBody::from(d.report);
        Self {
            id: r.id,
            reporter_id: r.reporter_id,
            reported_id: r.reported_id,
            reasons: r.reasons,
            details: r.details,
            context: r.context,
            conversation_id: r.conversation_id,
            status: r.status,
            priority: r.priority,
            low_trust: r.low_trust,
            resolution: r.resolution,
            resolved_by: r.resolved_by,
            resolved_at: r.resolved_at,
            created_at: r.created_at,
            target_auto_hidden: r.target_auto_hidden,
            target_open_reports: r.target_open_reports,
            target_status: r.target_status,
            target_first_name: r.target_first_name,
            claim: r.claim,
            reporter_first_name: d.reporter_first_name,
            evidence: d.evidence.into_iter().map(Into::into).collect(),
            target_reports: d.target_reports.into_iter().map(Into::into).collect(),
            target_actions: d.target_actions.into_iter().map(Into::into).collect(),
        }
    }
}

// The body of `adminReport`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ReportOutput)]
#[serde(deny_unknown_fields)]
pub struct ReportOutputBody {
    pub report: ReportDetailBody,
}

// `UserFlagType` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum FlagTypeChoice {
    #[serde(rename = "AUTO_HIDDEN")]
    AutoHidden,
    #[serde(rename = "RATE_LIMITED")]
    RateLimited,
}

impl FlagTypeChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutoHidden => "AUTO_HIDDEN",
            Self::RateLimited => "RATE_LIMITED",
        }
    }

    fn of(s: &str) -> Self {
        if s == "AUTO_HIDDEN" {
            Self::AutoHidden
        } else {
            Self::RateLimited
        }
    }
}

// An unresolved flag in the queue (MOD-39).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = FlagItem)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlagItemBody {
    id: String,
    user_id: String,
    #[schema(required = true)]
    user_name: Option<String>,
    #[schema(required = true)]
    user_status: Option<String>,
    #[schema(inline)]
    r#type: FlagTypeChoice,
    #[schema(inline)]
    priority: PriorityChoice,
    #[schema(value_type = Value, required = true)]
    details: Option<Value>,
    #[schema(required = true)]
    resolution: Option<String>,
    created_at: DateTime<Utc>,
    #[schema(required = true)]
    resolved_at: Option<DateTime<Utc>>,
}

impl From<FlagItem> for FlagItemBody {
    fn from(f: FlagItem) -> Self {
        Self {
            id: f.id,
            user_id: f.user_id,
            user_name: f.user_name,
            user_status: f.user_status,
            r#type: FlagTypeChoice::of(&f.r#type),
            priority: PriorityChoice::of(&f.priority),
            details: f.details,
            resolution: f.resolution,
            created_at: f.created_at,
            resolved_at: f.resolved_at,
        }
    }
}

// The body of `adminDismissFlag`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = FlagOutput)]
#[serde(deny_unknown_fields)]
pub struct FlagOutputBody {
    pub flag: FlagItemBody,
}

// A report count per status.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = StatusCount)]
#[serde(deny_unknown_fields)]
pub struct StatusCountBody {
    #[schema(inline)]
    status: ReportStatusChoice,
    #[schema(format = Int64)]
    count: i64,
}

// The numbers of MOD-92.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = QueueCounts)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueueCountsBody {
    #[schema(nullable = true)]
    reports_by_status: Vec<StatusCountBody>,
    #[schema(format = Int64)]
    auto_hidden: i64,
    #[schema(required = true)]
    oldest_open_report_at: Option<DateTime<Utc>>,
    #[schema(format = Int64)]
    my_claims: i64,
    #[schema(format = Int64)]
    open_flags: i64,
    #[schema(format = Int64)]
    pending_appeals: i64,
}

impl From<QueueCountsView> for QueueCountsBody {
    fn from(c: QueueCountsView) -> Self {
        Self {
            reports_by_status: c
                .reports_by_status
                .into_iter()
                .map(|StatusCount { status, count }| StatusCountBody {
                    status: ReportStatusChoice::of(&status),
                    count,
                })
                .collect(),
            auto_hidden: c.auto_hidden,
            oldest_open_report_at: c.oldest_open_report_at,
            my_claims: c.my_claims,
            open_flags: c.open_flags,
            pending_appeals: c.pending_appeals,
        }
    }
}

// The body of `adminModerationQueueCounts`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CountsOutput)]
#[serde(deny_unknown_fields)]
pub struct CountsOutputBody {
    pub counts: QueueCountsBody,
}

// `ReportReason` on the wire.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum ReportReasonChoice {
    #[serde(rename = "FAKE_PROFILE")]
    FakeProfile,
    #[serde(rename = "INAPPROPRIATE_PHOTOS")]
    InappropriatePhotos,
    #[serde(rename = "INAPPROPRIATE_MESSAGES")]
    InappropriateMessages,
    #[serde(rename = "HARASSMENT")]
    Harassment,
    #[serde(rename = "SPAM_SCAM")]
    SpamScam,
    #[serde(rename = "UNDERAGE")]
    Underage,
    #[serde(rename = "OFFLINE_BEHAVIOR")]
    OfflineBehavior,
    #[serde(rename = "OTHER")]
    Other,
}

impl ReportReasonChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FakeProfile => "FAKE_PROFILE",
            Self::InappropriatePhotos => "INAPPROPRIATE_PHOTOS",
            Self::InappropriateMessages => "INAPPROPRIATE_MESSAGES",
            Self::Harassment => "HARASSMENT",
            Self::SpamScam => "SPAM_SCAM",
            Self::Underage => "UNDERAGE",
            Self::OfflineBehavior => "OFFLINE_BEHAVIOR",
            Self::Other => "OTHER",
        }
    }
}

// `ReportDecision` on the wire.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum ReportDecisionChoice {
    #[serde(rename = "DISMISS")]
    Dismiss,
    #[serde(rename = "ACTION")]
    Action,
}

impl From<ReportDecisionChoice> for ReportDecision {
    fn from(d: ReportDecisionChoice) -> Self {
        match d {
            ReportDecisionChoice::Dismiss => Self::Dismiss,
            ReportDecisionChoice::Action => Self::Action,
        }
    }
}

// `DismissReason` on the wire.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum DismissReasonChoice {
    #[serde(rename = "NOT_A_VIOLATION")]
    NotAViolation,
    #[serde(rename = "NO_ACTION")]
    NoAction,
}

impl DismissReasonChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAViolation => "NOT_A_VIOLATION",
            Self::NoAction => "NO_ACTION",
        }
    }
}

// The action of an ACTION decision.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = SanctionInput)]
#[serde(deny_unknown_fields)]
pub struct SanctionInputBody {
    #[schema(inline)]
    pub r#type: super::schemas::ActionTypeChoice,
    /// Reason key (MOD-16)
    #[schema(max_length = 64)]
    pub reason: String,
    /// Suspension length, 1 to 90 days
    #[serde(default)]
    #[schema(format = Int64, nullable = false)]
    pub days: Option<i64>,
}

impl SanctionInputBody {
    pub fn kind(&self) -> ModerationActionType {
        self.r#type.into()
    }
}

// The "reports" block of a member's detail page: reports and flags against them.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ReportsSectionData)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportsSectionBody {
    /// Reports against the member
    #[schema(nullable = true)]
    reports: Vec<super::schemas::AppealReportBody>,
    /// Reports the member filed
    #[schema(nullable = true)]
    made: Vec<ReportMadeBody>,
    #[schema(nullable = true)]
    flags: Vec<FlagItemBody>,
}

// A report the member filed against someone else.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ReportMade)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportMadeBody {
    id: String,
    /// The reported member
    other_user_id: String,
    #[schema(nullable = true)]
    reasons: Vec<String>,
    #[schema(inline)]
    status: ReportStatusChoice,
    #[schema(required = true)]
    resolution: Option<String>,
    created_at: DateTime<Utc>,
    #[schema(required = true)]
    resolved_at: Option<DateTime<Utc>>,
}

impl From<ReportMade> for ReportMadeBody {
    fn from(r: ReportMade) -> Self {
        Self {
            id: r.id,
            other_user_id: r.other_user_id,
            reasons: r.reasons,
            status: ReportStatusChoice::of(&r.status),
            resolution: r.resolution,
            created_at: r.created_at,
            resolved_at: r.resolved_at,
        }
    }
}

impl From<ReportsSectionView> for ReportsSectionBody {
    fn from(v: ReportsSectionView) -> Self {
        let reports: Vec<ReportSummary> = v.reports;
        Self {
            reports: reports.into_iter().map(Into::into).collect(),
            made: v.made.into_iter().map(Into::into).collect(),
            flags: v.flags.into_iter().map(Into::into).collect(),
        }
    }
}
