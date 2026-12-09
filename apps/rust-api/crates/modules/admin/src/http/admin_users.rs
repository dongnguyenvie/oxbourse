//! `adminUsers`: `GET /v1/admin/users`, the member search of the console (ADM-8).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{MemberStatus, SubscriptionTier};
use oxb_kernel_core::{AppError, FieldError, PageInput};
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::caller;
use crate::app::{UseCases, UserListItem, UserSearch};

const FIRST_MAX: i64 = 100;

// `MemberStatus` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum MemberStatusChoice {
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

impl From<MemberStatusChoice> for MemberStatus {
    fn from(s: MemberStatusChoice) -> Self {
        match s {
            MemberStatusChoice::Onboarding => Self::Onboarding,
            MemberStatusChoice::Active => Self::Active,
            MemberStatusChoice::Paused => Self::Paused,
            MemberStatusChoice::Hidden => Self::Hidden,
            MemberStatusChoice::Suspended => Self::Suspended,
            MemberStatusChoice::Banned => Self::Banned,
            MemberStatusChoice::Deleted => Self::Deleted,
        }
    }
}

// `SubscriptionTier` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum TierChoice {
    #[serde(rename = "FREE")]
    Free,
    #[serde(rename = "PREMIUM")]
    Premium,
}

impl From<TierChoice> for SubscriptionTier {
    fn from(t: TierChoice) -> Self {
        match t {
            TierChoice::Free => Self::Free,
            TierChoice::Premium => Self::Premium,
        }
    }
}

// An optional boolean query parameter.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum FlagChoice {
    #[serde(rename = "true")]
    True,
    #[serde(rename = "false")]
    False,
}

impl FlagChoice {
    fn value(self) -> bool {
        matches!(self, Self::True)
    }
}

// The query of `adminUsers`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminUsersQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// Member id, first name (prefix), email or Google/Apple subject (the last two need user:read_private)
    #[serde(default)]
    #[param(max_length = 254)]
    query: Option<String>,
    #[serde(default)]
    #[param(inline)]
    status: Option<MemberStatusChoice>,
    #[serde(default)]
    #[param(inline)]
    tier: Option<TierChoice>,
    /// Has an unresolved automatic flag
    #[serde(default)]
    #[param(inline)]
    flagged: Option<FlagChoice>,
    #[serde(default, rename = "hasOpenReport")]
    #[param(inline)]
    has_open_report: Option<FlagChoice>,
}

fn default_first() -> i64 {
    20
}

// One row of the member search.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = UserListItem)]
pub struct UserListItemBody {
    id: String,
    /// Masked without user:read_private; null for a deleted account
    #[schema(required = true)]
    email: Option<String>,
    #[schema(required = true)]
    first_name: Option<String>,
    #[schema(value_type = String)]
    status: MemberStatusChoice,
    deleted: bool,
    created_at: DateTime<Utc>,
    flagged: bool,
    has_open_report: bool,
}

// A page of members (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageUserListItem)]
pub struct PageUserListItem {
    #[schema(nullable = true)]
    data: Vec<UserListItemBody>,
    page_info: PageInfoBody,
}

impl From<UserListItem> for UserListItemBody {
    fn from(i: UserListItem) -> Self {
        Self {
            id: i.id,
            email: i.email,
            first_name: i.first_name,
            status: status_choice(i.status),
            deleted: i.deleted,
            created_at: i.created_at,
            flagged: i.flagged,
            has_open_report: i.has_open_report,
        }
    }
}

fn status_choice(s: MemberStatus) -> MemberStatusChoice {
    match s {
        MemberStatus::Onboarding => MemberStatusChoice::Onboarding,
        MemberStatus::Active => MemberStatusChoice::Active,
        MemberStatus::Paused => MemberStatusChoice::Paused,
        MemberStatus::Hidden => MemberStatusChoice::Hidden,
        MemberStatus::Suspended => MemberStatusChoice::Suspended,
        MemberStatus::Banned => MemberStatusChoice::Banned,
        MemberStatus::Deleted => MemberStatusChoice::Deleted,
    }
}

#[utoipa::path(
    get,
    path = "/admin/users",
    operation_id = "adminUsers",
    tag = "admin-users",
    summary = "Search members (user:read); the email is masked without user:read_private",
    security(("adminBearer" = [])),
    params(AdminUsersQuery),
    responses((status = 200, description = "OK", body = PageUserListItem))
)]
pub(super) async fn admin_users(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    AdminAuth(admin): AdminAuth,
    Query(q): Query<AdminUsersQuery>,
) -> HttpResult<Json<PageUserListItem>> {
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(AppError::validation([FieldError::new(
            "query.first",
            "expected number between 1 and 100",
        )])
        .into());
    }
    let page = cases
        .admin_users(
            &caller(&ctx),
            &admin,
            UserSearch {
                query: q.query.unwrap_or_default(),
                status: q.status.map(Into::into),
                tier: q.tier.map(Into::into),
                flagged: q.flagged.map(FlagChoice::value),
                has_open_report: q.has_open_report.map(FlagChoice::value),
                can_see_private: false,
                page: PageInput {
                    first: q.first,
                    after: q.after,
                },
            },
        )
        .await?;
    Ok(Json(PageUserListItem {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}
