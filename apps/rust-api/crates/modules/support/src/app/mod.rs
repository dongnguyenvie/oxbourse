//! The use cases of the support module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx.

mod admin_close_support_request;
mod admin_support_request;
mod admin_support_requests;
mod confirm_support_screenshot_upload;
mod create_support_screenshot_upload;
mod mail_job;
mod mails;
mod reader;
mod submit_support_request;
#[cfg(test)]
#[path = "../../tests/harness/mod.rs"]
pub(crate) mod testing;

pub use admin_close_support_request::{AdminCloseSupportRequestInput, Meta};
pub use admin_support_requests::{RequestsPage, RequestsPageInput};
pub use create_support_screenshot_upload::ScreenshotUploadInput;
pub use reader::Row;
pub use submit_support_request::SubmitSupportRequestInput;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_audit::AuditWriter;
use oxb_infra_mailer::TemplatedMailer;
use oxb_infra_queue::Queue;
use oxb_infra_ratelimit::{Limiter, Rule};
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError};
use oxb_kernel_http::{AdminPrincipal, GuardState, Guards, RequestContext, StaffCall};
use oxb_mod_files_port::{FileRef, PresignRequest, UploadRef};
use oxb_mod_users_port::support::SupportMember;

use crate::domain::{ListFilter, Request, SUBMIT_LIMIT, SUBMIT_WINDOW};

/// The `support_requests` table. `conn` is the pool or the open transaction.
#[async_trait]
pub trait Repository: Send + Sync {
    async fn create(&self, conn: Conn<'_>, r: &Request) -> Result<(), DbError>;
    async fn find(&self, conn: Conn<'_>, id: &str) -> Result<Option<Request>, DbError>;
    /// Up to `limit` requests of a group with id above `after_id`, oldest first.
    async fn list_group(
        &self,
        conn: Conn<'_>,
        filter: ListFilter,
        group: i32,
        after_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Request>, DbError>;
    async fn count(&self, conn: Conn<'_>, filter: ListFilter) -> Result<i64, DbError>;
    /// Moves an OPEN request to CLOSED (a note, when given, replaces `admin_note`); whether this
    /// call did it.
    async fn close(
        &self,
        conn: Conn<'_>,
        id: &str,
        actor_id: &str,
        note: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
}

/// What the module asks of the files module (screenshots, APP-20b); `oxb_app` adapts it.
#[async_trait]
pub trait Files: Send + Sync {
    async fn presign(&self, user_id: &str, r: PresignRequest) -> Result<UploadRef, AppError>;
    async fn confirm(&self, id: &str, user_id: &str) -> Result<FileRef, AppError>;
    async fn get(&self, id: &str, user_id: &str) -> Result<FileRef, AppError>;
    async fn attach(&self, id: &str, user_id: &str) -> Result<bool, AppError>;
    async fn release(&self, id: &str) -> Result<(), AppError>;
    async fn read_url(&self, id: &str, ttl: Duration) -> Result<Option<String>, AppError>;
}

/// The account behind signed-in requests, one batch per call (users).
#[async_trait]
pub trait Members: Send + Sync {
    async fn members(&self, ids: &[String]) -> Result<HashMap<String, SupportMember>, AppError>;
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub jobs: Arc<dyn Queue>,
    pub files: Arc<dyn Files>,
    pub members: Arc<dyn Members>,
    pub audit: Arc<dyn AuditWriter>,
    pub mail: Arc<TemplatedMailer>,
    pub limiter: Arc<dyn Limiter>,
    pub guards: Arc<Guards>,
    /// `SUPPORT_INBOX_EMAIL` (empty when unset).
    pub inbox_email: String,
    /// The inbox link in the staff mail (`PUBLIC_WEB_URL` + `/admin/support`).
    pub admin_url: String,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    files: Arc<dyn Files>,
    members: Arc<dyn Members>,
    audit: Arc<dyn AuditWriter>,
    mail: Arc<TemplatedMailer>,
    limiter: Arc<dyn Limiter>,
    guards: Arc<Guards>,
    inbox_email: String,
    admin_url: String,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            repo: c.repo,
            db: c.db,
            clock: c.clock,
            jobs: c.jobs,
            files: c.files,
            members: c.members,
            audit: c.audit,
            mail: c.mail,
            limiter: c.limiter,
            guards: c.guards,
            inbox_email: c.inbox_email,
            admin_url: c.admin_url,
        }
    }

    /// The member of an `Authorization` header when it carries a valid access token, else `None`:
    /// the website form is anonymous.
    pub async fn optional_member(&self, authorization: Option<&str>) -> Option<String> {
        authorization?;
        self.guards
            .member(authorization)
            .await
            .ok()
            .map(|m| m.user_id)
    }

    /// Counts one submission of the caller (`rl:support.submit:user:<id>` or `:ip:<ip>`, 5 per 24 h):
    /// the wait before the next allowed call when refused. A limiter error lets the call through.
    pub async fn submit_retry_after(&self, user_id: Option<&str>, ip: &str) -> Option<Duration> {
        let caller = match user_id {
            Some(u) => format!("user:{u}"),
            None => format!("ip:{ip}"),
        };
        let rule = Rule {
            limit: SUBMIT_LIMIT,
            window: SUBMIT_WINDOW,
        };
        match self
            .limiter
            .allow(&format!("rl:support.submit:{caller}"), rule)
            .await
        {
            Ok(o) if !o.allowed => Some(o.retry_after),
            Ok(_) => None,
            Err(e) => {
                tracing::warn!(error = %e, "support: rate limit unavailable");
                None
            }
        }
    }

    /// Refuses with 403 `PERMISSION_REQUIRED`, audited, unless the staff role grants `permission`
    /// (the one staff check, ADM-6, ENG-71).
    pub async fn require(
        &self,
        admin: &AdminPrincipal,
        ctx: &RequestContext,
        operation: &str,
        permission: PermissionKey,
    ) -> Result<(), AppError> {
        self.guards
            .require_permission(StaffCall {
                admin,
                operation,
                permission,
                ip: &ctx.client.ip,
                user_agent: &ctx.client.user_agent,
                request_id: &ctx.request_id,
            })
            .await
    }
}

/// Gives the `AdminAuth` and `MemberAuth` extractors the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
