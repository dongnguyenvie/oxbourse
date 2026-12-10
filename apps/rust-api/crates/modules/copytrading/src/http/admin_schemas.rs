//! What the staff operations share (CPY-50): the page size, the audit `Meta` of a request and the
//! staff views of an application and a portfolio.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_http::PageInfoBody;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::schemas::{ApplicationStatus, PortfolioStatus, VisibilityChoice, invalid};
use crate::app::{AdminLeadApplication, AdminLeadPortfolio, Meta};

/// Largest page size.
const FIRST_MAX: i64 = 100;

/// Page size when `first` is absent.
pub fn default_first() -> i64 {
    20
}

/// The page size within 1..=100.
pub fn first(value: i64) -> Result<i64, AppError> {
    if !(1..=FIRST_MAX).contains(&value) {
        return Err(invalid("query.first", "expected number between 1 and 100"));
    }
    Ok(value)
}

/// The `Meta` of a staff request, for the audit log.
pub fn meta(ctx: oxb_kernel_http::RequestContext) -> Meta {
    Meta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    }
}

// A lead application in the staff queue (CPY-50).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminLeadApplication)]
pub struct AdminLeadApplicationBody {
    id: Uuid,
    member_id: Uuid,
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
    /// The staff account that decided it
    #[schema(nullable = true)]
    decided_by: Option<Uuid>,
}

impl From<AdminLeadApplication> for AdminLeadApplicationBody {
    fn from(a: AdminLeadApplication) -> Self {
        let x = a.application;
        Self {
            id: x.id,
            member_id: a.member_id,
            nickname: x.nickname,
            bio: x.bio,
            avatar_file_id: x.avatar_file_id,
            status: ApplicationStatus::of(&x.status),
            reason: x.reason,
            created_at: x.created_at,
            decided_at: x.decided_at,
            decided_by: a.decided_by,
        }
    }
}

// A single application answer of staff (ENG-60, CPY-77): `{ application }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminLeadApplicationResponse {
    pub application: AdminLeadApplicationBody,
}

impl From<AdminLeadApplication> for AdminLeadApplicationResponse {
    fn from(v: AdminLeadApplication) -> Self {
        Self {
            application: v.into(),
        }
    }
}

// A page of lead applications (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageAdminLeadApplication)]
pub struct PageAdminLeadApplicationBody {
    #[schema(nullable = true)]
    pub data: Vec<AdminLeadApplicationBody>,
    pub page_info: PageInfoBody,
}

// A lead portfolio in the staff list (CPY-50).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminLeadPortfolio)]
pub struct AdminLeadPortfolioBody {
    id: Uuid,
    member_id: Uuid,
    nickname: String,
    bio: String,
    visibility: VisibilityChoice,
    max_copiers: i32,
    /// The staff cap on `maxCopiers`
    staff_max_copiers: i32,
    /// Minor units of USDT, an integer in a string
    min_copy_amount: String,
    /// Profit share in basis points
    profit_share_bps: i32,
    status: PortfolioStatus,
    /// Hidden from the leaderboard
    hidden: bool,
    /// The reason of the last staff moderation, shown to the lead trader
    #[schema(nullable = true)]
    moderation_reason: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<AdminLeadPortfolio> for AdminLeadPortfolioBody {
    fn from(a: AdminLeadPortfolio) -> Self {
        let p = a.portfolio;
        Self {
            id: p.id,
            member_id: a.member_id,
            nickname: p.nickname,
            bio: p.bio,
            visibility: p.visibility.into(),
            max_copiers: p.max_copiers,
            staff_max_copiers: p.staff_max_copiers,
            min_copy_amount: p.min_copy_amount.to_string(),
            profit_share_bps: p.profit_share_bps,
            status: if p.status == "suspended" {
                PortfolioStatus::Suspended
            } else {
                PortfolioStatus::Active
            },
            hidden: a.hidden,
            moderation_reason: a.moderation_reason,
            created_at: p.created_at,
            updated_at: p.updated_at,
        }
    }
}

// A single portfolio answer of staff (ENG-60, CPY-77): `{ portfolio }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminLeadPortfolioResponse {
    pub portfolio: AdminLeadPortfolioBody,
}

impl From<AdminLeadPortfolio> for AdminLeadPortfolioResponse {
    fn from(v: AdminLeadPortfolio) -> Self {
        Self {
            portfolio: v.into(),
        }
    }
}

// A page of lead portfolios (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageAdminLeadPortfolio)]
pub struct PageAdminLeadPortfolioBody {
    #[schema(nullable = true)]
    pub data: Vec<AdminLeadPortfolioBody>,
    pub page_info: PageInfoBody,
}
