//! DTOs shared by the operations of the module.

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::ModerationActionType;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::RequestContext;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::app::{AppealAction, AppealItem, BanEntryView, Meta};
use crate::domain::Action as ActionRow;
use crate::domain::ReportSummary;

/// The 422 validation error of a field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// Where the request came from, for the audit row.
pub fn meta(ctx: &RequestContext) -> Meta {
    let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    Meta {
        request_id: some(&ctx.request_id),
        ip: some(&ctx.client.ip),
        user_agent: some(&ctx.client.user_agent),
    }
}

// `ModerationActionType` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum ActionTypeChoice {
    #[serde(rename = "BAN")]
    Ban,
    #[serde(rename = "RESTORE")]
    Restore,
    #[serde(rename = "SUSPEND")]
    Suspend,
    #[serde(rename = "WARN")]
    Warn,
}

impl From<ActionTypeChoice> for ModerationActionType {
    fn from(c: ActionTypeChoice) -> Self {
        match c {
            ActionTypeChoice::Warn => Self::Warn,
            ActionTypeChoice::Suspend => Self::Suspend,
            ActionTypeChoice::Ban => Self::Ban,
            ActionTypeChoice::Restore => Self::Restore,
        }
    }
}

fn action_type(s: &str) -> ActionTypeChoice {
    match s {
        "SUSPEND" => ActionTypeChoice::Suspend,
        "BAN" => ActionTypeChoice::Ban,
        "RESTORE" => ActionTypeChoice::Restore,
        _ => ActionTypeChoice::Warn,
    }
}

// A moderation action.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Action)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionBody {
    id: String,
    user_id: String,
    #[schema(inline)]
    r#type: ActionTypeChoice,
    reason: String,
    note: String,
    #[schema(required = true)]
    expires_at: Option<DateTime<Utc>>,
    #[schema(required = true)]
    actor_id: Option<String>,
    #[schema(required = true)]
    report_id: Option<String>,
    #[schema(required = true)]
    acknowledged_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<ActionRow> for ActionBody {
    fn from(a: ActionRow) -> Self {
        Self {
            r#type: action_type(&a.r#type),
            id: a.id,
            user_id: a.user_id,
            reason: a.reason,
            note: a.note,
            expires_at: a.expires_at,
            actor_id: a.actor_id,
            report_id: a.report_id,
            acknowledged_at: a.acknowledged_at,
            created_at: a.created_at,
        }
    }
}

// The body of `adminModerateUser`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ActionOutput)]
#[serde(deny_unknown_fields)]
pub struct ActionOutputBody {
    pub action: ActionBody,
}

// The body of `adminModerationActions`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ActionsOutput)]
#[serde(deny_unknown_fields)]
pub struct ActionsOutputBody {
    #[schema(nullable = true)]
    pub actions: Vec<ActionBody>,
}

// The `ok` answer of the module.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ModerationOKOutput)]
#[serde(deny_unknown_fields)]
pub struct ModerationOkOutputBody {
    ok: bool,
}

impl ModerationOkOutputBody {
    pub fn new() -> Self {
        Self { ok: true }
    }
}

// A banned value, by its hash prefix only.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = BanEntry)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BanEntryBody {
    id: String,
    #[schema(inline)]
    kind: BanKindChoice,
    hash_prefix: String,
    reason: String,
    #[schema(required = true)]
    user_id: Option<String>,
    #[schema(required = true)]
    actor_id: Option<String>,
    #[schema(required = true)]
    actor_email: Option<String>,
    #[schema(required = true)]
    action_id: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<BanEntryView> for BanEntryBody {
    fn from(v: BanEntryView) -> Self {
        let e = v.entry;
        Self {
            kind: BanKindChoice::of(&e.kind),
            id: e.id,
            hash_prefix: v.hash_prefix,
            reason: e.reason,
            user_id: e.user_id,
            actor_id: e.actor_id,
            actor_email: v.actor_email,
            action_id: e.action_id,
            created_at: e.created_at,
        }
    }
}

// The kind of a ban entry.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum BanKindChoice {
    #[serde(rename = "EMAIL")]
    Email,
    #[serde(rename = "PHONE")]
    Phone,
    #[serde(rename = "PROVIDER_SUBJECT")]
    ProviderSubject,
}

impl BanKindChoice {
    fn of(s: &str) -> Self {
        match s {
            "PROVIDER_SUBJECT" => Self::ProviderSubject,
            "PHONE" => Self::Phone,
            _ => Self::Email,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Email => "EMAIL",
            Self::ProviderSubject => "PROVIDER_SUBJECT",
            Self::Phone => "PHONE",
        }
    }
}

// The body of `adminAddBanEntry`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = BanEntryOutput)]
#[serde(deny_unknown_fields)]
pub struct BanEntryOutputBody {
    pub entry: BanEntryBody,
}

// The status of an appeal.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum AppealStatusChoice {
    #[serde(rename = "OVERTURNED")]
    Overturned,
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "UPHELD")]
    Upheld,
}

impl AppealStatusChoice {
    pub fn of(s: &str) -> Self {
        match s {
            "UPHELD" => Self::Upheld,
            "OVERTURNED" => Self::Overturned,
            _ => Self::Pending,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Upheld => "UPHELD",
            Self::Overturned => "OVERTURNED",
        }
    }
}

// The sanction an appeal is about.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum SanctionKind {
    #[serde(rename = "BAN")]
    Ban,
    #[serde(rename = "SUSPEND")]
    Suspend,
}

impl SanctionKind {
    pub fn of(s: &str) -> Self {
        if s == "SUSPEND" {
            Self::Suspend
        } else {
            Self::Ban
        }
    }
}

// The status of a report.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum ReportStatusChoice {
    #[serde(rename = "ACTIONED")]
    Actioned,
    #[serde(rename = "DISMISSED")]
    Dismissed,
    #[serde(rename = "IN_REVIEW")]
    InReview,
    #[serde(rename = "OPEN")]
    Open,
}

impl ReportStatusChoice {
    pub fn of(s: &str) -> Self {
        match s {
            "ACTIONED" => Self::Actioned,
            "DISMISSED" => Self::Dismissed,
            "IN_REVIEW" => Self::InReview,
            _ => Self::Open,
        }
    }
}

// The original sanction of an appeal.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AppealAction)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppealActionBody {
    id: String,
    #[schema(inline)]
    r#type: SanctionKind,
    reason: String,
    note: String,
    #[schema(required = true)]
    expires_at: Option<DateTime<Utc>>,
    #[schema(required = true)]
    actor_id: Option<String>,
    #[schema(required = true)]
    actor_name: Option<String>,
    #[schema(required = true)]
    report_id: Option<String>,
    #[schema(format = Int64)]
    ban_entries: i64,
    created_at: DateTime<Utc>,
}

impl From<AppealAction> for AppealActionBody {
    fn from(a: AppealAction) -> Self {
        Self {
            r#type: SanctionKind::of(&a.r#type),
            id: a.id,
            reason: a.reason,
            note: a.note,
            expires_at: a.expires_at,
            actor_id: a.actor_id,
            actor_name: a.actor_name,
            report_id: a.report_id,
            ban_entries: a.ban_entries,
            created_at: a.created_at,
        }
    }
}

// A report about the appealing member.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AppealReport)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppealReportBody {
    id: String,
    #[schema(nullable = true)]
    reasons: Vec<String>,
    #[schema(required = true)]
    details: Option<String>,
    #[schema(inline)]
    status: ReportStatusChoice,
    #[schema(required = true)]
    resolution: Option<String>,
    #[schema(format = Int64)]
    evidence_count: i64,
    created_at: DateTime<Utc>,
}

impl From<ReportSummary> for AppealReportBody {
    fn from(r: ReportSummary) -> Self {
        Self {
            id: r.id,
            reasons: r.reasons,
            details: r.details,
            status: ReportStatusChoice::of(&r.status),
            resolution: r.resolution,
            evidence_count: r.evidence_count,
            created_at: r.created_at,
        }
    }
}

// An appeal in the admin queue.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AppealItem)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppealItemBody {
    id: String,
    #[schema(inline)]
    status: AppealStatusChoice,
    message: String,
    locale: String,
    user_id: String,
    #[schema(required = true)]
    user_name: Option<String>,
    #[schema(required = true)]
    user_status: Option<String>,
    action: AppealActionBody,
    #[schema(nullable = true)]
    reports: Vec<AppealReportBody>,
    #[schema(required = true)]
    note: Option<String>,
    #[schema(required = true)]
    decided_by: Option<String>,
    #[schema(required = true)]
    decided_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<AppealItem> for AppealItemBody {
    fn from(a: AppealItem) -> Self {
        Self {
            status: AppealStatusChoice::of(&a.status),
            id: a.id,
            message: a.message,
            locale: a.locale,
            user_id: a.user_id,
            user_name: a.user_name,
            user_status: a.user_status,
            action: a.action.into(),
            reports: a.reports.into_iter().map(Into::into).collect(),
            note: a.note,
            decided_by: a.decided_by,
            decided_at: a.decided_at,
            created_at: a.created_at,
        }
    }
}

// The body of `adminDecideBanAppeal`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AppealOutput)]
#[serde(deny_unknown_fields)]
pub struct AppealOutputBody {
    pub appeal: AppealItemBody,
}
