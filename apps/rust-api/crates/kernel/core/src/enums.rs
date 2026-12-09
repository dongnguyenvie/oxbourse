//! Enums mirrored from `packages/core` `enums` (ENG-596), same names and string values.
//! Values are persisted, changing one is a migration.

// Variants mirror `packages/core` one to one and carry their persisted string; the enum doc names the source.
#![allow(missing_docs)]

use serde::{Deserialize, Serialize};

/// `AdminStatus` (`packages/core` `admin.enum.ts`).
/// Admin console vocabularies: staff accounts and the metrics dashboard (admin.md).
/// Stored as strings in the database and exposed as OpenAPI string enums by the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdminStatus {
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "DISABLED")]
    Disabled,
}

impl AdminStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [AdminStatus] = &[AdminStatus::Active, AdminStatus::Disabled];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            AdminStatus::Active => "ACTIVE",
            AdminStatus::Disabled => "DISABLED",
        }
    }
}

/// `AdminMetric` (`packages/core` `admin.enum.ts`).
/// Metrics of the admin dashboard (admin.md "Metrics dashboard"). The value is stored in `daily_metrics.metric`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdminMetric {
    #[serde(rename = "DAU")]
    Dau,
    #[serde(rename = "WAU")]
    Wau,
    #[serde(rename = "MAU")]
    Mau,
    #[serde(rename = "SIGN_UPS")]
    SignUps,
    #[serde(rename = "ONBOARDING_COMPLETIONS")]
    OnboardingCompletions,
    #[serde(rename = "FIRST_MESSAGES")]
    FirstMessages,
    #[serde(rename = "MESSAGES")]
    Messages,
    #[serde(rename = "REPORTS")]
    Reports,
    #[serde(rename = "BANS")]
    Bans,
    #[serde(rename = "ACTIVE_SUBSCRIPTIONS")]
    ActiveSubscriptions,
    #[serde(rename = "REVENUE")]
    Revenue,
}

impl AdminMetric {
    /// Every value, in declaration order.
    pub const ALL: &'static [AdminMetric] = &[
        AdminMetric::Dau,
        AdminMetric::Wau,
        AdminMetric::Mau,
        AdminMetric::SignUps,
        AdminMetric::OnboardingCompletions,
        AdminMetric::FirstMessages,
        AdminMetric::Messages,
        AdminMetric::Reports,
        AdminMetric::Bans,
        AdminMetric::ActiveSubscriptions,
        AdminMetric::Revenue,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            AdminMetric::Dau => "DAU",
            AdminMetric::Wau => "WAU",
            AdminMetric::Mau => "MAU",
            AdminMetric::SignUps => "SIGN_UPS",
            AdminMetric::OnboardingCompletions => "ONBOARDING_COMPLETIONS",
            AdminMetric::FirstMessages => "FIRST_MESSAGES",
            AdminMetric::Messages => "MESSAGES",
            AdminMetric::Reports => "REPORTS",
            AdminMetric::Bans => "BANS",
            AdminMetric::ActiveSubscriptions => "ACTIVE_SUBSCRIPTIONS",
            AdminMetric::Revenue => "REVENUE",
        }
    }
}

/// `MetricAggregation` (`packages/core` `admin.enum.ts`).
/// How a metric's daily values make the period value of a KPI tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MetricAggregation {
    #[serde(rename = "SUM")]
    Sum,
    #[serde(rename = "AVERAGE")]
    Average,
    #[serde(rename = "LAST")]
    Last,
}

impl MetricAggregation {
    /// Every value, in declaration order.
    pub const ALL: &'static [MetricAggregation] = &[
        MetricAggregation::Sum,
        MetricAggregation::Average,
        MetricAggregation::Last,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            MetricAggregation::Sum => "SUM",
            MetricAggregation::Average => "AVERAGE",
            MetricAggregation::Last => "LAST",
        }
    }
}

/// `AuthProvider` (`packages/core` `auth.enum.ts`).
/// How a member signs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuthProvider {
    #[serde(rename = "EMAIL")]
    Email,
    #[serde(rename = "GOOGLE")]
    Google,
    #[serde(rename = "APPLE")]
    Apple,
    #[serde(rename = "PHONE")]
    Phone,
    #[serde(rename = "FACEBOOK")]
    Facebook,
}

impl AuthProvider {
    /// Every value, in declaration order.
    pub const ALL: &'static [AuthProvider] = &[
        AuthProvider::Email,
        AuthProvider::Google,
        AuthProvider::Apple,
        AuthProvider::Phone,
        AuthProvider::Facebook,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            AuthProvider::Email => "EMAIL",
            AuthProvider::Google => "GOOGLE",
            AuthProvider::Apple => "APPLE",
            AuthProvider::Phone => "PHONE",
            AuthProvider::Facebook => "FACEBOOK",
        }
    }
}

/// `FacebookTokenKind` (`packages/core` `auth.enum.ts`).
/// What a client sends to `signInWithFacebook` (ACC-170): a Graph access token or an iOS Limited Login OIDC token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FacebookTokenKind {
    #[serde(rename = "ACCESS_TOKEN")]
    AccessToken,
    #[serde(rename = "LIMITED_LOGIN")]
    LimitedLogin,
}

impl FacebookTokenKind {
    /// Every value, in declaration order.
    pub const ALL: &'static [FacebookTokenKind] = &[
        FacebookTokenKind::AccessToken,
        FacebookTokenKind::LimitedLogin,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            FacebookTokenKind::AccessToken => "ACCESS_TOKEN",
            FacebookTokenKind::LimitedLogin => "LIMITED_LOGIN",
        }
    }
}

/// `DevicePlatform` (`packages/core` `auth.enum.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DevicePlatform {
    #[serde(rename = "IOS")]
    Ios,
    #[serde(rename = "ANDROID")]
    Android,
    #[serde(rename = "WEB")]
    Web,
}

impl DevicePlatform {
    /// Every value, in declaration order.
    pub const ALL: &'static [DevicePlatform] = &[
        DevicePlatform::Ios,
        DevicePlatform::Android,
        DevicePlatform::Web,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            DevicePlatform::Ios => "IOS",
            DevicePlatform::Android => "ANDROID",
            DevicePlatform::Web => "WEB",
        }
    }
}

/// `LegalDocumentType` (`packages/core` `auth.enum.ts`).
/// APP-8: legal documents that carry a published version. Community Guidelines are never accepted separately (APP-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LegalDocumentType {
    #[serde(rename = "TERMS")]
    Terms,
    #[serde(rename = "PRIVACY")]
    Privacy,
    #[serde(rename = "COMMUNITY_GUIDELINES")]
    CommunityGuidelines,
}

impl LegalDocumentType {
    /// Every value, in declaration order.
    pub const ALL: &'static [LegalDocumentType] = &[
        LegalDocumentType::Terms,
        LegalDocumentType::Privacy,
        LegalDocumentType::CommunityGuidelines,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            LegalDocumentType::Terms => "TERMS",
            LegalDocumentType::Privacy => "PRIVACY",
            LegalDocumentType::CommunityGuidelines => "COMMUNITY_GUIDELINES",
        }
    }
}

/// `ConsentDocument` (`packages/core` `auth.enum.ts`).
/// Legal documents a member consents to: the subset of LegalDocumentType with the same values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConsentDocument {
    #[serde(rename = "TERMS")]
    Terms,
    #[serde(rename = "PRIVACY")]
    Privacy,
}

impl ConsentDocument {
    /// Every value, in declaration order.
    pub const ALL: &'static [ConsentDocument] = &[ConsentDocument::Terms, ConsentDocument::Privacy];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            ConsentDocument::Terms => "TERMS",
            ConsentDocument::Privacy => "PRIVACY",
        }
    }
}

/// `MemberStatus` (`packages/core` `auth.enum.ts`).
/// Member lifecycle, see specs/oxbourse/accounts.md "Member status".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MemberStatus {
    #[serde(rename = "ONBOARDING")]
    Onboarding,
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "PAUSED")]
    Paused,
    #[serde(rename = "HIDDEN")]
    Hidden,
    #[serde(rename = "SUSPENDED")]
    Suspended,
    #[serde(rename = "BANNED")]
    Banned,
    #[serde(rename = "DELETED")]
    Deleted,
}

impl MemberStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [MemberStatus] = &[
        MemberStatus::Onboarding,
        MemberStatus::Active,
        MemberStatus::Paused,
        MemberStatus::Hidden,
        MemberStatus::Suspended,
        MemberStatus::Banned,
        MemberStatus::Deleted,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            MemberStatus::Onboarding => "ONBOARDING",
            MemberStatus::Active => "ACTIVE",
            MemberStatus::Paused => "PAUSED",
            MemberStatus::Hidden => "HIDDEN",
            MemberStatus::Suspended => "SUSPENDED",
            MemberStatus::Banned => "BANNED",
            MemberStatus::Deleted => "DELETED",
        }
    }
}

/// `MessageKind` (`packages/core` `chat.enum.ts`).
/// CHA-5: one type per message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MessageKind {
    #[serde(rename = "TEXT")]
    Text,
    #[serde(rename = "PHOTO")]
    Photo,
}

impl MessageKind {
    /// Every value, in declaration order.
    pub const ALL: &'static [MessageKind] = &[MessageKind::Text, MessageKind::Photo];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            MessageKind::Text => "TEXT",
            MessageKind::Photo => "PHOTO",
        }
    }
}

/// `MessageStatus` (`packages/core` `chat.enum.ts`).
/// CHA-11 as the sender sees it. `delivered` is Later (see chat.md CHA-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MessageStatus {
    #[serde(rename = "SENDING")]
    Sending,
    #[serde(rename = "SENT")]
    Sent,
    #[serde(rename = "READ")]
    Read,
}

impl MessageStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [MessageStatus] = &[
        MessageStatus::Sending,
        MessageStatus::Sent,
        MessageStatus::Read,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            MessageStatus::Sending => "SENDING",
            MessageStatus::Sent => "SENT",
            MessageStatus::Read => "READ",
        }
    }
}

/// `FileStatus` (`packages/core` `file-media.enum.ts`).
/// File vocabularies stored in the database and exposed in the OpenAPI document. Centralised
/// because the API writes the rows and the clients build uploads from the same
/// closed sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileStatus {
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "UPLOADED")]
    Uploaded,
    #[serde(rename = "ATTACHED")]
    Attached,
    #[serde(rename = "DELETED")]
    Deleted,
}

impl FileStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [FileStatus] = &[
        FileStatus::Pending,
        FileStatus::Uploaded,
        FileStatus::Attached,
        FileStatus::Deleted,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            FileStatus::Pending => "PENDING",
            FileStatus::Uploaded => "UPLOADED",
            FileStatus::Attached => "ATTACHED",
            FileStatus::Deleted => "DELETED",
        }
    }
}

/// `FileFeatureType` (`packages/core` `file-media.enum.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileFeatureType {
    #[serde(rename = "PROFILE_PHOTO")]
    ProfilePhoto,
    #[serde(rename = "CHAT_PHOTO")]
    ChatPhoto,
    #[serde(rename = "SUPPORT_SCREENSHOT")]
    SupportScreenshot,
}

impl FileFeatureType {
    /// Every value, in declaration order.
    pub const ALL: &'static [FileFeatureType] = &[
        FileFeatureType::ProfilePhoto,
        FileFeatureType::ChatPhoto,
        FileFeatureType::SupportScreenshot,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            FileFeatureType::ProfilePhoto => "PROFILE_PHOTO",
            FileFeatureType::ChatPhoto => "CHAT_PHOTO",
            FileFeatureType::SupportScreenshot => "SUPPORT_SCREENSHOT",
        }
    }
}

/// `MarketingConsentSource` (`packages/core` `marketing.enum.ts`).
/// MKT-3: where a consent change came from. Persisted; add values, never rename.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MarketingConsentSource {
    #[serde(rename = "SETTINGS")]
    Settings,
    #[serde(rename = "ONBOARDING")]
    Onboarding,
    #[serde(rename = "UNSUBSCRIBE_LINK")]
    UnsubscribeLink,
    #[serde(rename = "ONE_CLICK")]
    OneClick,
    #[serde(rename = "BOUNCE")]
    Bounce,
    #[serde(rename = "COMPLAINT")]
    Complaint,
}

impl MarketingConsentSource {
    /// Every value, in declaration order.
    pub const ALL: &'static [MarketingConsentSource] = &[
        MarketingConsentSource::Settings,
        MarketingConsentSource::Onboarding,
        MarketingConsentSource::UnsubscribeLink,
        MarketingConsentSource::OneClick,
        MarketingConsentSource::Bounce,
        MarketingConsentSource::Complaint,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            MarketingConsentSource::Settings => "SETTINGS",
            MarketingConsentSource::Onboarding => "ONBOARDING",
            MarketingConsentSource::UnsubscribeLink => "UNSUBSCRIBE_LINK",
            MarketingConsentSource::OneClick => "ONE_CLICK",
            MarketingConsentSource::Bounce => "BOUNCE",
            MarketingConsentSource::Complaint => "COMPLAINT",
        }
    }
}

/// `CampaignSegment` (`packages/core` `marketing.enum.ts`).
/// MKT-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CampaignSegment {
    #[serde(rename = "ALL_OPTED_IN")]
    AllOptedIn,
    #[serde(rename = "INACTIVE_14_DAYS")]
    Inactive14Days,
    #[serde(rename = "INACTIVE_30_DAYS")]
    Inactive30Days,
    #[serde(rename = "ONBOARDING_UNFINISHED")]
    OnboardingUnfinished,
}

impl CampaignSegment {
    /// Every value, in declaration order.
    pub const ALL: &'static [CampaignSegment] = &[
        CampaignSegment::AllOptedIn,
        CampaignSegment::Inactive14Days,
        CampaignSegment::Inactive30Days,
        CampaignSegment::OnboardingUnfinished,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            CampaignSegment::AllOptedIn => "ALL_OPTED_IN",
            CampaignSegment::Inactive14Days => "INACTIVE_14_DAYS",
            CampaignSegment::Inactive30Days => "INACTIVE_30_DAYS",
            CampaignSegment::OnboardingUnfinished => "ONBOARDING_UNFINISHED",
        }
    }
}

/// `CampaignStatus` (`packages/core` `marketing.enum.ts`).
/// MKT-11.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CampaignStatus {
    #[serde(rename = "DRAFT")]
    Draft,
    #[serde(rename = "SCHEDULED")]
    Scheduled,
    #[serde(rename = "SENDING")]
    Sending,
    #[serde(rename = "SENT")]
    Sent,
    #[serde(rename = "CANCELLED")]
    Cancelled,
}

impl CampaignStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [CampaignStatus] = &[
        CampaignStatus::Draft,
        CampaignStatus::Scheduled,
        CampaignStatus::Sending,
        CampaignStatus::Sent,
        CampaignStatus::Cancelled,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            CampaignStatus::Draft => "DRAFT",
            CampaignStatus::Scheduled => "SCHEDULED",
            CampaignStatus::Sending => "SENDING",
            CampaignStatus::Sent => "SENT",
            CampaignStatus::Cancelled => "CANCELLED",
        }
    }
}

/// `OnboardingStep` (`packages/core` `member.enum.ts`).
/// ACC-180: the onboarding step; `NAME` until the first name is saved, then `DONE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OnboardingStep {
    #[serde(rename = "NAME")]
    Name,
    #[serde(rename = "DONE")]
    Done,
}

impl OnboardingStep {
    /// Every value, in declaration order.
    pub const ALL: &'static [OnboardingStep] = &[OnboardingStep::Name, OnboardingStep::Done];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            OnboardingStep::Name => "NAME",
            OnboardingStep::Done => "DONE",
        }
    }
}

/// `Locale` (`packages/core` `member.enum.ts`).
/// UI and email language; default `EN` (SUMMARY decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Locale {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "vi")]
    Vi,
}

impl Locale {
    /// Every value, in declaration order.
    pub const ALL: &'static [Locale] = &[Locale::En, Locale::Vi];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Vi => "vi",
        }
    }
}

/// `DataExportStatus` (`packages/core` `member.enum.ts`).
/// ACC-140..145: personal data export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DataExportStatus {
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "READY")]
    Ready,
    #[serde(rename = "FAILED")]
    Failed,
    #[serde(rename = "EXPIRED")]
    Expired,
}

impl DataExportStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [DataExportStatus] = &[
        DataExportStatus::Pending,
        DataExportStatus::Ready,
        DataExportStatus::Failed,
        DataExportStatus::Expired,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            DataExportStatus::Pending => "PENDING",
            DataExportStatus::Ready => "READY",
            DataExportStatus::Failed => "FAILED",
            DataExportStatus::Expired => "EXPIRED",
        }
    }
}

/// `ModerationActionType` (`packages/core` `moderation.enum.ts`).
/// moderation.md Actions: the sanctions a moderator takes on a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModerationActionType {
    #[serde(rename = "WARN")]
    Warn,
    #[serde(rename = "SUSPEND")]
    Suspend,
    #[serde(rename = "BAN")]
    Ban,
    #[serde(rename = "RESTORE")]
    Restore,
}

impl ModerationActionType {
    /// Every value, in declaration order.
    pub const ALL: &'static [ModerationActionType] = &[
        ModerationActionType::Warn,
        ModerationActionType::Suspend,
        ModerationActionType::Ban,
        ModerationActionType::Restore,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            ModerationActionType::Warn => "WARN",
            ModerationActionType::Suspend => "SUSPEND",
            ModerationActionType::Ban => "BAN",
            ModerationActionType::Restore => "RESTORE",
        }
    }
}

/// `QueueItemType` (`packages/core` `moderation.enum.ts`).
/// MOD-12: what a claim holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QueueItemType {
    #[serde(rename = "REPORT")]
    Report,
}

impl QueueItemType {
    /// Every value, in declaration order.
    pub const ALL: &'static [QueueItemType] = &[QueueItemType::Report];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            QueueItemType::Report => "REPORT",
        }
    }
}

/// `ReportDecision` (`packages/core` `moderation.enum.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportDecision {
    #[serde(rename = "DISMISS")]
    Dismiss,
    #[serde(rename = "ACTION")]
    Action,
}

impl ReportDecision {
    /// Every value, in declaration order.
    pub const ALL: &'static [ReportDecision] = &[ReportDecision::Dismiss, ReportDecision::Action];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            ReportDecision::Dismiss => "DISMISS",
            ReportDecision::Action => "ACTION",
        }
    }
}

/// `DismissReason` (`packages/core` `moderation.enum.ts`).
/// MOD-15: how a dismissed report is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DismissReason {
    #[serde(rename = "NOT_A_VIOLATION")]
    NotAViolation,
    #[serde(rename = "NO_ACTION")]
    NoAction,
}

impl DismissReason {
    /// Every value, in declaration order.
    pub const ALL: &'static [DismissReason] =
        &[DismissReason::NotAViolation, DismissReason::NoAction];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            DismissReason::NotAViolation => "NOT_A_VIOLATION",
            DismissReason::NoAction => "NO_ACTION",
        }
    }
}

/// `AppealStatus` (`packages/core` `moderation.enum.ts`).
/// MOD-81: what the sign-in refusal says about appealing the sanction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AppealStatus {
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "UPHELD")]
    Upheld,
    #[serde(rename = "OVERTURNED")]
    Overturned,
    #[serde(rename = "UNAVAILABLE")]
    Unavailable,
}

impl AppealStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [AppealStatus] = &[
        AppealStatus::None,
        AppealStatus::Pending,
        AppealStatus::Upheld,
        AppealStatus::Overturned,
        AppealStatus::Unavailable,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            AppealStatus::None => "NONE",
            AppealStatus::Pending => "PENDING",
            AppealStatus::Upheld => "UPHELD",
            AppealStatus::Overturned => "OVERTURNED",
            AppealStatus::Unavailable => "UNAVAILABLE",
        }
    }
}

/// `AppealDecision` (`packages/core` `moderation.enum.ts`).
/// MOD-85.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AppealDecision {
    #[serde(rename = "UPHOLD")]
    Uphold,
    #[serde(rename = "OVERTURN")]
    Overturn,
}

impl AppealDecision {
    /// Every value, in declaration order.
    pub const ALL: &'static [AppealDecision] = &[AppealDecision::Uphold, AppealDecision::Overturn];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            AppealDecision::Uphold => "UPHOLD",
            AppealDecision::Overturn => "OVERTURN",
        }
    }
}

/// `NotificationType` (`packages/core` `notification.enum.ts`).
/// notifications.md "Types": the kind of a push. Carried in queued jobs and push data; add values, never rename.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NotificationType {
    #[serde(rename = "new_message")]
    NewMessage,
}

impl NotificationType {
    /// Every value, in declaration order.
    pub const ALL: &'static [NotificationType] = &[NotificationType::NewMessage];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            NotificationType::NewMessage => "new_message",
        }
    }
}

/// `PermissionKey` (`packages/core` `permission.enum.ts`).
/// Every grantable staff permission, in `resource:verb` form.
/// RBAC covers staff only (admin console): members carry no
/// role. This enum is the single source of truth for permission keys — handlers
/// check a member (`@PoliciesGuard({ permissions: [PermissionKey.ADMIN_WRITE] })`),
/// the seed writes them into the `permissions` table, and roles grant a subset
/// (see ROLE_PERMISSIONS). Never write the raw string.
/// The *value* is persisted (permissions.key) — renaming a member is safe,
/// changing its string value is a migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PermissionKey {
    #[serde(rename = "user:read")]
    UserRead,
    #[serde(rename = "user:read_private")]
    UserReadPrivate,
    #[serde(rename = "user:warn")]
    UserWarn,
    #[serde(rename = "user:suspend")]
    UserSuspend,
    #[serde(rename = "user:ban")]
    UserBan,
    #[serde(rename = "user:restore")]
    UserRestore,
    #[serde(rename = "report:read")]
    ReportRead,
    #[serde(rename = "report:resolve")]
    ReportResolve,
    #[serde(rename = "flag:review")]
    FlagReview,
    #[serde(rename = "evidence:read")]
    EvidenceRead,
    #[serde(rename = "ban_list:read")]
    BanListRead,
    #[serde(rename = "ban_list:write")]
    BanListWrite,
    #[serde(rename = "support:read")]
    SupportRead,
    #[serde(rename = "support:reply")]
    SupportReply,
    #[serde(rename = "subscription:read")]
    SubscriptionRead,
    #[serde(rename = "metrics:read")]
    MetricsRead,
    #[serde(rename = "revenue:read")]
    RevenueRead,
    #[serde(rename = "audit:read")]
    AuditRead,
    #[serde(rename = "app_config:write")]
    AppConfigWrite,
    #[serde(rename = "admin:write")]
    AdminWrite,
    #[serde(rename = "campaign:write")]
    CampaignWrite,
}

impl PermissionKey {
    /// Every value, in declaration order.
    pub const ALL: &'static [PermissionKey] = &[
        PermissionKey::UserRead,
        PermissionKey::UserReadPrivate,
        PermissionKey::UserWarn,
        PermissionKey::UserSuspend,
        PermissionKey::UserBan,
        PermissionKey::UserRestore,
        PermissionKey::ReportRead,
        PermissionKey::ReportResolve,
        PermissionKey::FlagReview,
        PermissionKey::EvidenceRead,
        PermissionKey::BanListRead,
        PermissionKey::BanListWrite,
        PermissionKey::SupportRead,
        PermissionKey::SupportReply,
        PermissionKey::SubscriptionRead,
        PermissionKey::MetricsRead,
        PermissionKey::RevenueRead,
        PermissionKey::AuditRead,
        PermissionKey::AppConfigWrite,
        PermissionKey::AdminWrite,
        PermissionKey::CampaignWrite,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            PermissionKey::UserRead => "user:read",
            PermissionKey::UserReadPrivate => "user:read_private",
            PermissionKey::UserWarn => "user:warn",
            PermissionKey::UserSuspend => "user:suspend",
            PermissionKey::UserBan => "user:ban",
            PermissionKey::UserRestore => "user:restore",
            PermissionKey::ReportRead => "report:read",
            PermissionKey::ReportResolve => "report:resolve",
            PermissionKey::FlagReview => "flag:review",
            PermissionKey::EvidenceRead => "evidence:read",
            PermissionKey::BanListRead => "ban_list:read",
            PermissionKey::BanListWrite => "ban_list:write",
            PermissionKey::SupportRead => "support:read",
            PermissionKey::SupportReply => "support:reply",
            PermissionKey::SubscriptionRead => "subscription:read",
            PermissionKey::MetricsRead => "metrics:read",
            PermissionKey::RevenueRead => "revenue:read",
            PermissionKey::AuditRead => "audit:read",
            PermissionKey::AppConfigWrite => "app_config:write",
            PermissionKey::AdminWrite => "admin:write",
            PermissionKey::CampaignWrite => "campaign:write",
        }
    }
}

/// `PhotoModerationStatus` (`packages/core` `photo.enum.ts`).
/// CHA-8: processing state of a chat photo (`Message.photoStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PhotoModerationStatus {
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "APPROVED")]
    Approved,
    #[serde(rename = "REJECTED")]
    Rejected,
}

impl PhotoModerationStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [PhotoModerationStatus] = &[
        PhotoModerationStatus::Pending,
        PhotoModerationStatus::Approved,
        PhotoModerationStatus::Rejected,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            PhotoModerationStatus::Pending => "PENDING",
            PhotoModerationStatus::Approved => "APPROVED",
            PhotoModerationStatus::Rejected => "REJECTED",
        }
    }
}

/// `RoleName` (`packages/core` `role-name.enum.ts`).
/// An admin account's role (`admin_accounts.role`). A role grants a fixed PermissionKey set (see
/// ROLE_PERMISSIONS); ADMIN's set is a strict superset of MODERATOR's. Members of the app have no role.
/// The *value* is persisted, so renaming a member is safe but changing its string value is a migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoleName {
    #[serde(rename = "moderator")]
    Moderator,
    #[serde(rename = "admin")]
    Admin,
}

impl RoleName {
    /// Every value, in declaration order.
    pub const ALL: &'static [RoleName] = &[RoleName::Moderator, RoleName::Admin];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            RoleName::Moderator => "moderator",
            RoleName::Admin => "admin",
        }
    }
}

/// `ReportReason` (`packages/core` `safety.enum.ts`).
/// safety.md "Reasons". Stored upper-case; the clients map them to the EN / VI labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportReason {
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

impl ReportReason {
    /// Every value, in declaration order.
    pub const ALL: &'static [ReportReason] = &[
        ReportReason::FakeProfile,
        ReportReason::InappropriatePhotos,
        ReportReason::InappropriateMessages,
        ReportReason::Harassment,
        ReportReason::SpamScam,
        ReportReason::Underage,
        ReportReason::OfflineBehavior,
        ReportReason::Other,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            ReportReason::FakeProfile => "FAKE_PROFILE",
            ReportReason::InappropriatePhotos => "INAPPROPRIATE_PHOTOS",
            ReportReason::InappropriateMessages => "INAPPROPRIATE_MESSAGES",
            ReportReason::Harassment => "HARASSMENT",
            ReportReason::SpamScam => "SPAM_SCAM",
            ReportReason::Underage => "UNDERAGE",
            ReportReason::OfflineBehavior => "OFFLINE_BEHAVIOR",
            ReportReason::Other => "OTHER",
        }
    }
}

/// `ReportContext` (`packages/core` `safety.enum.ts`).
/// SAF-9: where the report was filed from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportContext {
    #[serde(rename = "PROFILE")]
    Profile,
    #[serde(rename = "CHAT")]
    Chat,
}

impl ReportContext {
    /// Every value, in declaration order.
    pub const ALL: &'static [ReportContext] = &[ReportContext::Profile, ReportContext::Chat];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            ReportContext::Profile => "PROFILE",
            ReportContext::Chat => "CHAT",
        }
    }
}

/// `ReportStatus` (`packages/core` `safety.enum.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportStatus {
    #[serde(rename = "OPEN")]
    Open,
    #[serde(rename = "IN_REVIEW")]
    InReview,
    #[serde(rename = "ACTIONED")]
    Actioned,
    #[serde(rename = "DISMISSED")]
    Dismissed,
}

impl ReportStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [ReportStatus] = &[
        ReportStatus::Open,
        ReportStatus::InReview,
        ReportStatus::Actioned,
        ReportStatus::Dismissed,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            ReportStatus::Open => "OPEN",
            ReportStatus::InReview => "IN_REVIEW",
            ReportStatus::Actioned => "ACTIONED",
            ReportStatus::Dismissed => "DISMISSED",
        }
    }
}

/// `ReportResolution` (`packages/core` `safety.enum.ts`).
/// MOD-15 / SAF-22: how moderation closed a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportResolution {
    #[serde(rename = "NOT_A_VIOLATION")]
    NotAViolation,
    #[serde(rename = "NO_ACTION")]
    NoAction,
    #[serde(rename = "WARN")]
    Warn,
    #[serde(rename = "SUSPEND")]
    Suspend,
    #[serde(rename = "BAN")]
    Ban,
    #[serde(rename = "RESTORE")]
    Restore,
}

impl ReportResolution {
    /// Every value, in declaration order.
    pub const ALL: &'static [ReportResolution] = &[
        ReportResolution::NotAViolation,
        ReportResolution::NoAction,
        ReportResolution::Warn,
        ReportResolution::Suspend,
        ReportResolution::Ban,
        ReportResolution::Restore,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            ReportResolution::NotAViolation => "NOT_A_VIOLATION",
            ReportResolution::NoAction => "NO_ACTION",
            ReportResolution::Warn => "WARN",
            ReportResolution::Suspend => "SUSPEND",
            ReportResolution::Ban => "BAN",
            ReportResolution::Restore => "RESTORE",
        }
    }
}

/// `ModerationPriority` (`packages/core` `safety.enum.ts`).
/// Moderation queue priority (MOD-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModerationPriority {
    #[serde(rename = "NORMAL")]
    Normal,
    #[serde(rename = "URGENT")]
    Urgent,
}

impl ModerationPriority {
    /// Every value, in declaration order.
    pub const ALL: &'static [ModerationPriority] =
        &[ModerationPriority::Normal, ModerationPriority::Urgent];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            ModerationPriority::Normal => "NORMAL",
            ModerationPriority::Urgent => "URGENT",
        }
    }
}

/// `UserFlagType` (`packages/core` `safety.enum.ts`).
/// Automatic flags for moderators. `RATE_LIMITED` a member who hit a hard cap (the report limit),
/// `AUTO_HIDDEN` SAF-18 / SAF-16.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UserFlagType {
    #[serde(rename = "RATE_LIMITED")]
    RateLimited,
    #[serde(rename = "AUTO_HIDDEN")]
    AutoHidden,
}

impl UserFlagType {
    /// Every value, in declaration order.
    pub const ALL: &'static [UserFlagType] = &[UserFlagType::RateLimited, UserFlagType::AutoHidden];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            UserFlagType::RateLimited => "RATE_LIMITED",
            UserFlagType::AutoHidden => "AUTO_HIDDEN",
        }
    }
}

/// `SubscriptionStore` (`packages/core` `subscription.enum.ts`).
/// Where a purchase was made. Real money only goes through the stores (P7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SubscriptionStore {
    #[serde(rename = "APP_STORE")]
    AppStore,
    #[serde(rename = "PLAY_STORE")]
    PlayStore,
}

impl SubscriptionStore {
    /// Every value, in declaration order.
    pub const ALL: &'static [SubscriptionStore] =
        &[SubscriptionStore::AppStore, SubscriptionStore::PlayStore];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SubscriptionStore::AppStore => "APP_STORE",
            SubscriptionStore::PlayStore => "PLAY_STORE",
        }
    }
}

/// `StoreEnvironment` (`packages/core` `subscription.enum.ts`).
/// The store's environment a transaction was made in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoreEnvironment {
    #[serde(rename = "SANDBOX")]
    Sandbox,
    #[serde(rename = "PRODUCTION")]
    Production,
}

impl StoreEnvironment {
    /// Every value, in declaration order.
    pub const ALL: &'static [StoreEnvironment] =
        &[StoreEnvironment::Sandbox, StoreEnvironment::Production];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            StoreEnvironment::Sandbox => "SANDBOX",
            StoreEnvironment::Production => "PRODUCTION",
        }
    }
}

/// `StoreTransactionStatus` (`packages/core` `subscription.enum.ts`).
/// Lifecycle of one store transaction (the subscription as the store reports it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoreTransactionStatus {
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "GRACE")]
    Grace,
    #[serde(rename = "ON_HOLD")]
    OnHold,
    #[serde(rename = "EXPIRED")]
    Expired,
    #[serde(rename = "REVOKED")]
    Revoked,
}

impl StoreTransactionStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [StoreTransactionStatus] = &[
        StoreTransactionStatus::Active,
        StoreTransactionStatus::Grace,
        StoreTransactionStatus::OnHold,
        StoreTransactionStatus::Expired,
        StoreTransactionStatus::Revoked,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            StoreTransactionStatus::Active => "ACTIVE",
            StoreTransactionStatus::Grace => "GRACE",
            StoreTransactionStatus::OnHold => "ON_HOLD",
            StoreTransactionStatus::Expired => "EXPIRED",
            StoreTransactionStatus::Revoked => "REVOKED",
        }
    }
}

/// `EntitlementStatus` (`packages/core` `subscription.enum.ts`).
/// SUB-15: state of one granted plan. `ACTIVE` and `GRACE` count; the rest do not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntitlementStatus {
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "GRACE")]
    Grace,
    #[serde(rename = "EXPIRED")]
    Expired,
    #[serde(rename = "REVOKED")]
    Revoked,
}

impl EntitlementStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [EntitlementStatus] = &[
        EntitlementStatus::Active,
        EntitlementStatus::Grace,
        EntitlementStatus::Expired,
        EntitlementStatus::Revoked,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            EntitlementStatus::Active => "ACTIVE",
            EntitlementStatus::Grace => "GRACE",
            EntitlementStatus::Expired => "EXPIRED",
            EntitlementStatus::Revoked => "REVOKED",
        }
    }
}

/// `StoreOfferType` (`packages/core` `subscription.enum.ts`).
/// SUB-25: how a store transaction was discounted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoreOfferType {
    #[serde(rename = "INTRODUCTORY")]
    Introductory,
    #[serde(rename = "PROMOTIONAL")]
    Promotional,
    #[serde(rename = "OFFER_CODE")]
    OfferCode,
}

impl StoreOfferType {
    /// Every value, in declaration order.
    pub const ALL: &'static [StoreOfferType] = &[
        StoreOfferType::Introductory,
        StoreOfferType::Promotional,
        StoreOfferType::OfferCode,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            StoreOfferType::Introductory => "INTRODUCTORY",
            StoreOfferType::Promotional => "PROMOTIONAL",
            StoreOfferType::OfferCode => "OFFER_CODE",
        }
    }
}

/// `EntitlementSource` (`packages/core` `subscription.enum.ts`).
/// SUB-29: what granted an entitlement. Only the store grants one here; a fork adds its own sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntitlementSource {
    #[serde(rename = "STORE")]
    Store,
}

impl EntitlementSource {
    /// Every value, in declaration order.
    pub const ALL: &'static [EntitlementSource] = &[EntitlementSource::Store];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            EntitlementSource::Store => "STORE",
        }
    }
}

/// `SubscriptionPeriod` (`packages/core` `subscription.enum.ts`).
/// Billing period of a product, in months.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubscriptionPeriod {
    /// 1 month(s).
    Month1 = 1,
    /// 6 month(s).
    Month6 = 6,
    /// 12 month(s).
    Month12 = 12,
}

impl SubscriptionPeriod {
    /// Every value.
    pub const ALL: &'static [SubscriptionPeriod] = &[
        SubscriptionPeriod::Month1,
        SubscriptionPeriod::Month6,
        SubscriptionPeriod::Month12,
    ];

    /// Months of the period.
    pub fn months(self) -> i32 {
        self as i32
    }
}

/// `SubscriptionTier` (`packages/core` `subscription.enum.ts`).
/// SUB-4: a member's tier is the highest active subscription; `FREE` without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SubscriptionTier {
    #[serde(rename = "FREE")]
    Free,
    #[serde(rename = "PREMIUM")]
    Premium,
}

impl SubscriptionTier {
    /// Every value, in declaration order.
    pub const ALL: &'static [SubscriptionTier] =
        &[SubscriptionTier::Free, SubscriptionTier::Premium];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SubscriptionTier::Free => "FREE",
            SubscriptionTier::Premium => "PREMIUM",
        }
    }
}

/// `Entitlement` (`packages/core` `subscription.enum.ts`).
/// Paid features the API enforces (SUB table "Entitlements"). Not the `entitlements` table, which
/// is a plan granted to a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Entitlement {
    #[serde(rename = "PREMIUM")]
    Premium,
}

impl Entitlement {
    /// Every value, in declaration order.
    pub const ALL: &'static [Entitlement] = &[Entitlement::Premium];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            Entitlement::Premium => "PREMIUM",
        }
    }
}

/// `SupportCategory` (`packages/core` `support.enum.ts`).
/// APP-15: what the requester is writing about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SupportCategory {
    #[serde(rename = "ACCOUNT")]
    Account,
    #[serde(rename = "BILLING")]
    Billing,
    #[serde(rename = "SAFETY")]
    Safety,
    #[serde(rename = "BUG")]
    Bug,
    #[serde(rename = "FEEDBACK")]
    Feedback,
    #[serde(rename = "OTHER")]
    Other,
}

impl SupportCategory {
    /// Every value, in declaration order.
    pub const ALL: &'static [SupportCategory] = &[
        SupportCategory::Account,
        SupportCategory::Billing,
        SupportCategory::Safety,
        SupportCategory::Bug,
        SupportCategory::Feedback,
        SupportCategory::Other,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SupportCategory::Account => "ACCOUNT",
            SupportCategory::Billing => "BILLING",
            SupportCategory::Safety => "SAFETY",
            SupportCategory::Bug => "BUG",
            SupportCategory::Feedback => "FEEDBACK",
            SupportCategory::Other => "OTHER",
        }
    }
}

/// `SupportRequestStatus` (`packages/core` `support.enum.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SupportRequestStatus {
    #[serde(rename = "OPEN")]
    Open,
    #[serde(rename = "CLOSED")]
    Closed,
}

impl SupportRequestStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [SupportRequestStatus] =
        &[SupportRequestStatus::Open, SupportRequestStatus::Closed];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SupportRequestStatus::Open => "OPEN",
            SupportRequestStatus::Closed => "CLOSED",
        }
    }
}

/// `SpotOrderStatus` (`packages/core` `spot.enum.ts`).
/// Spot order status (SPT-12)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpotOrderStatus {
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "NEW")]
    New,
    #[serde(rename = "PARTIALLY_FILLED")]
    PartiallyFilled,
    #[serde(rename = "FILLED")]
    Filled,
    #[serde(rename = "CANCELED")]
    Canceled,
    #[serde(rename = "EXPIRED")]
    Expired,
    #[serde(rename = "REJECTED")]
    Rejected,
}

impl SpotOrderStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [SpotOrderStatus] = &[
        SpotOrderStatus::Pending,
        SpotOrderStatus::New,
        SpotOrderStatus::PartiallyFilled,
        SpotOrderStatus::Filled,
        SpotOrderStatus::Canceled,
        SpotOrderStatus::Expired,
        SpotOrderStatus::Rejected,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SpotOrderStatus::Pending => "PENDING",
            SpotOrderStatus::New => "NEW",
            SpotOrderStatus::PartiallyFilled => "PARTIALLY_FILLED",
            SpotOrderStatus::Filled => "FILLED",
            SpotOrderStatus::Canceled => "CANCELED",
            SpotOrderStatus::Expired => "EXPIRED",
            SpotOrderStatus::Rejected => "REJECTED",
        }
    }
}

/// `SpotOrderSide` (`packages/core` `spot.enum.ts`).
/// Spot order side (SPT-2)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpotOrderSide {
    #[serde(rename = "BUY")]
    Buy,
    #[serde(rename = "SELL")]
    Sell,
}

impl SpotOrderSide {
    /// Every value, in declaration order.
    pub const ALL: &'static [SpotOrderSide] = &[SpotOrderSide::Buy, SpotOrderSide::Sell];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SpotOrderSide::Buy => "BUY",
            SpotOrderSide::Sell => "SELL",
        }
    }
}

/// `SpotOrderType` (`packages/core` `spot.enum.ts`).
/// Spot order type (SPT-2)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpotOrderType {
    #[serde(rename = "LIMIT")]
    Limit,
    #[serde(rename = "MARKET")]
    Market,
}

impl SpotOrderType {
    /// Every value, in declaration order.
    pub const ALL: &'static [SpotOrderType] = &[SpotOrderType::Limit, SpotOrderType::Market];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SpotOrderType::Limit => "LIMIT",
            SpotOrderType::Market => "MARKET",
        }
    }
}

/// `SpotTimeInForce` (`packages/core` `spot.enum.ts`).
/// Spot time in force of a limit order (SPT-2)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpotTimeInForce {
    #[serde(rename = "GTC")]
    Gtc,
    #[serde(rename = "IOC")]
    Ioc,
    #[serde(rename = "FOK")]
    Fok,
    #[serde(rename = "POST_ONLY")]
    PostOnly,
}

impl SpotTimeInForce {
    /// Every value, in declaration order.
    pub const ALL: &'static [SpotTimeInForce] = &[
        SpotTimeInForce::Gtc,
        SpotTimeInForce::Ioc,
        SpotTimeInForce::Fok,
        SpotTimeInForce::PostOnly,
    ];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SpotTimeInForce::Gtc => "GTC",
            SpotTimeInForce::Ioc => "IOC",
            SpotTimeInForce::Fok => "FOK",
            SpotTimeInForce::PostOnly => "POST_ONLY",
        }
    }
}

/// `SpotMarketStatus` (`packages/core` `spot.enum.ts`).
/// Spot market status (SPT-9)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpotMarketStatus {
    #[serde(rename = "TRADING")]
    Trading,
    #[serde(rename = "HALTED")]
    Halted,
}

impl SpotMarketStatus {
    /// Every value, in declaration order.
    pub const ALL: &'static [SpotMarketStatus] =
        &[SpotMarketStatus::Trading, SpotMarketStatus::Halted];

    /// The persisted string.
    pub fn as_str(self) -> &'static str {
        match self {
            SpotMarketStatus::Trading => "TRADING",
            SpotMarketStatus::Halted => "HALTED",
        }
    }
}
