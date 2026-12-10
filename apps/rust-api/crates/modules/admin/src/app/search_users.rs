//! What the member search and detail read of other modules (ENG-567): the consumer traits `oxb_app`
//! adapts in `adapters/admin_users.rs`.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{MemberStatus, PermissionKey};
use oxb_kernel_core::{AppError, Page, PageInput};
use oxb_kernel_http::AdminPrincipal;
use serde_json::Value;

use super::UseCases;
use crate::domain::grants;

/// The filter of `adminUsers`.
#[derive(Debug, Clone, Default)]
pub struct UserSearch {
    pub query: String,
    pub status: Option<MemberStatus>,
    /// `user:read_private`: the email is shown whole and searchable.
    pub can_see_private: bool,
    pub page: PageInput,
}

/// One row of the member search.
#[derive(Debug, Clone, PartialEq)]
pub struct UserListItem {
    pub id: String,
    /// Masked without `user:read_private`; `None` for a deleted account.
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub status: MemberStatus,
    pub deleted: bool,
    pub created_at: DateTime<Utc>,
}

/// The member data the console searches, provided by the users module.
#[async_trait]
pub trait UserDirectory: Send + Sync {
    async fn search(&self, q: UserSearch) -> Result<Page<UserListItem>, AppError>;
    /// Whether the member exists.
    async fn exists(&self, user_id: &str) -> Result<bool, AppError>;
}

/// One block of a member's detail page (account, member, sessions), provided by the
/// module that owns the data.
#[async_trait]
pub trait DetailSection: Send + Sync {
    /// The key of the section in the response.
    fn name(&self) -> &'static str;
    /// The section as the wire carries it.
    async fn load(&self, user_id: &str, can_see_private: bool) -> Result<Value, AppError>;
}

/// The providers the member search and detail consume.
#[derive(Clone)]
pub struct Consumers {
    pub users: Arc<dyn UserDirectory>,
    pub sections: Vec<Arc<dyn DetailSection>>,
}

impl UseCases {
    /// Whether the role reads private member data.
    pub(super) fn can_see_private(admin: &AdminPrincipal) -> bool {
        grants(&admin.role, PermissionKey::UserReadPrivate)
    }
}
