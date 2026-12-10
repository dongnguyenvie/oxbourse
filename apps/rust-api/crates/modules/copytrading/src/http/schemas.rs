//! What the copytrading operations share: the application and portfolio bodies, the caller's member
//! id and the visibility on the wire.

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::MemberAuth;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::app::{Application, Portfolio};
use crate::domain::Visibility;

// Who can join a portfolio (CPY-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = PortfolioVisibility)]
pub enum VisibilityChoice {
    Public,
    Private,
}

impl From<VisibilityChoice> for Visibility {
    fn from(v: VisibilityChoice) -> Self {
        match v {
            VisibilityChoice::Public => Visibility::Public,
            VisibilityChoice::Private => Visibility::Private,
        }
    }
}

impl From<Visibility> for VisibilityChoice {
    fn from(v: Visibility) -> Self {
        match v {
            Visibility::Public => VisibilityChoice::Public,
            Visibility::Private => VisibilityChoice::Private,
        }
    }
}

// The status of a lead application (CPY-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = LeadApplicationStatus)]
pub enum ApplicationStatus {
    Pending,
    Approved,
    Rejected,
}

impl ApplicationStatus {
    pub(super) fn of(s: &str) -> Self {
        match s {
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            _ => Self::Pending,
        }
    }
}

// The status of a lead portfolio (CPY-50).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = LeadPortfolioStatus)]
pub enum PortfolioStatus {
    Active,
    Suspended,
}

// A lead trader application (CPY-1).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadApplication)]
pub struct ApplicationBody {
    id: Uuid,
    nickname: String,
    bio: String,
    #[schema(nullable = true)]
    avatar_file_id: Option<Uuid>,
    status: ApplicationStatus,
    /// The reason staff gave with the decision
    #[schema(nullable = true)]
    reason: Option<String>,
    created_at: DateTime<Utc>,
    #[schema(nullable = true)]
    decided_at: Option<DateTime<Utc>>,
}

impl From<Application> for ApplicationBody {
    fn from(a: Application) -> Self {
        Self {
            id: a.id,
            nickname: a.nickname,
            bio: a.bio,
            avatar_file_id: a.avatar_file_id,
            status: ApplicationStatus::of(&a.status),
            reason: a.reason,
            created_at: a.created_at,
            decided_at: a.decided_at,
        }
    }
}

// A lead portfolio with its profile and settings (CPY-2, CPY-3).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadPortfolio)]
pub struct PortfolioBody {
    id: Uuid,
    nickname: String,
    bio: String,
    #[schema(nullable = true)]
    avatar_file_id: Option<Uuid>,
    visibility: VisibilityChoice,
    /// Present when the portfolio is private
    #[schema(nullable = true)]
    invite_code: Option<String>,
    max_copiers: i32,
    /// The staff cap on `maxCopiers`
    staff_max_copiers: i32,
    /// Minor units of USDT, an integer in a string
    min_copy_amount: String,
    /// Profit share in basis points, 0 to 2000
    profit_share_bps: i32,
    /// Empty: every symbol
    allowed_symbols: Vec<String>,
    /// Slippage cap of mirrored orders in basis points; null: the exchange default (CPY-74)
    #[schema(nullable = true)]
    max_slippage_bps: Option<i32>,
    status: PortfolioStatus,
    /// The reason of the last staff moderation, null when never moderated
    #[schema(nullable = true)]
    moderation_reason: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl PortfolioStatus {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Suspended => "suspended",
        }
    }
}

impl ApplicationStatus {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }
}

impl From<Portfolio> for PortfolioBody {
    fn from(p: Portfolio) -> Self {
        Self {
            id: p.id,
            nickname: p.nickname,
            bio: p.bio,
            avatar_file_id: p.avatar_file_id,
            visibility: p.visibility.into(),
            invite_code: p.invite_code,
            max_copiers: p.max_copiers,
            staff_max_copiers: p.staff_max_copiers,
            min_copy_amount: p.min_copy_amount.to_string(),
            profit_share_bps: p.profit_share_bps,
            allowed_symbols: p.allowed_symbols,
            max_slippage_bps: p.max_slippage_bps,
            status: if p.status == "suspended" {
                PortfolioStatus::Suspended
            } else {
                PortfolioStatus::Active
            },
            moderation_reason: p.moderation_reason,
            created_at: p.created_at,
            updated_at: p.updated_at,
        }
    }
}

// A single application answer (ENG-60, CPY-77): `{ application }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadApplicationResponse {
    pub application: ApplicationBody,
}

impl From<Application> for LeadApplicationResponse {
    fn from(v: Application) -> Self {
        Self {
            application: v.into(),
        }
    }
}

// A single portfolio answer (ENG-60, CPY-77): `{ portfolio }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadPortfolioResponse {
    pub portfolio: PortfolioBody,
}

impl From<Portfolio> for LeadPortfolioResponse {
    fn from(v: Portfolio) -> Self {
        Self {
            portfolio: v.into(),
        }
    }
}

/// A 422 on one field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// The caller's member id.
pub fn member_id(auth: &MemberAuth) -> Result<Uuid, AppError> {
    auth.0
        .user_id
        .parse()
        .map_err(|_| AppError::internal("member id is not a uuid"))
}
