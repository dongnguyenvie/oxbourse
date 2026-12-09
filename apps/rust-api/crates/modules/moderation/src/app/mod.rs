//! The use cases of the moderation module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx.

mod acknowledge_moderation_notice;
mod act;
mod admin_add_ban_entry;
mod admin_appeal_queue;
mod admin_ban_entries;
mod admin_decide_ban_appeal;
mod admin_moderate_user;
mod admin_moderation_actions;
mod admin_remove_ban_entry;
mod appeal_items;
mod appeal_offers;
mod appeal_tokens;
mod audit;
mod claim_item;
mod claims;
mod dismiss_flag;
mod end_suspension_job;
mod flag_queue;
mod flags;
mod my_moderation_notices;
mod provider;
mod publish_action_taken;
mod queue_counts;
mod release_item;
mod report_case;
mod report_queue;
mod reports;
mod reports_section;
mod resolve_report;
mod submit_ban_appeal;
mod sweep_claims;
mod sweep_suspension_job;
#[cfg(test)]
pub(crate) mod testing;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_audit::AuditWriter;
use oxb_infra_events::Publisher;
use oxb_infra_queue::Queue;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::{AppError, Clock, codes};
use oxb_kernel_db::{Conn, Db, DbError, Tx};
use oxb_kernel_http::{AdminPrincipal, GuardState, Guards};

pub use act::{ActInput, Meta};
pub use admin_add_ban_entry::AddBanEntryInput;
pub use admin_ban_entries::{BanEntriesPage, BanEntryView};
pub use admin_moderate_user::ModerateUserInput;
pub use appeal_items::{AppealAction, AppealItem};
pub use appeal_offers::{AppealOffer, AppealOffers};
pub use claims::Claim;
pub use flags::FlagItem;
pub use provider::{AdminSections, BanHit, BanQuery, ModerationProvider};
pub use queue_counts::{QueueCountsView, StatusCount};
pub use report_case::{Evidence, EvidencePhoto, ReportDetail};
pub use reports::ReportItem;
pub use reports_section::{ReportMade, ReportsSectionView};
pub use resolve_report::{ResolveReportInput, SanctionInput};
pub use submit_ban_appeal::SubmittedAppeal;

use crate::domain::{
    Action, Appeal, BanEntry, ClaimRow, FlagRow, IdentityValue, MemberState, ReportCounts,
    ReportRow, ReportSummary, SnapshotRow, TargetStat, Transition,
};

/// Reads and writes of the tables the module owns.
#[async_trait]
pub trait Repository: Send + Sync {
    async fn create_action(&self, conn: Conn<'_>, a: &Action) -> Result<(), DbError>;
    async fn actions_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<Action>, DbError>;
    /// The unacknowledged WARN actions of the member, oldest first.
    async fn notices(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<Action>, DbError>;
    async fn acknowledge(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        action_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;
    async fn latest_suspend_id(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Option<String>, DbError>;
    async fn banned_between(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError>;
    /// Returns how many rows were inserted; a value already listed keeps its row (MOD-22).
    async fn insert_ban_entries(&self, conn: Conn<'_>, rows: &[BanEntry]) -> Result<u64, DbError>;
    /// Deletes the entries the member's bans wrote, except reason `underage` (MOD-18, MOD-22).
    async fn delete_ban_entries_of_bans(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<u64, DbError>;
    /// The oldest entry matching any hash.
    async fn find_ban_entry(
        &self,
        conn: Conn<'_>,
        hashes: &[String],
    ) -> Result<Option<BanEntry>, DbError>;
    /// Newest first, strictly after the keyset `(created_at, id)`.
    async fn ban_entries(
        &self,
        conn: Conn<'_>,
        after: Option<(DateTime<Utc>, String)>,
        limit: i64,
    ) -> Result<Vec<BanEntry>, DbError>;
    async fn ban_entry_by_hash(
        &self,
        conn: Conn<'_>,
        hash: &str,
    ) -> Result<Option<BanEntry>, DbError>;
    async fn ban_entry_by_id(&self, conn: Conn<'_>, id: &str) -> Result<Option<BanEntry>, DbError>;
    async fn delete_ban_entry(&self, conn: Conn<'_>, id: &str) -> Result<(), DbError>;
    async fn action_by_id(&self, conn: Conn<'_>, id: &str) -> Result<Option<Action>, DbError>;
    async fn actions_by_id(&self, conn: Conn<'_>, ids: &[String]) -> Result<Vec<Action>, DbError>;
    /// The member's newest action of a type.
    async fn latest_action(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        typ: &str,
    ) -> Result<Option<Action>, DbError>;
    /// Ban-list entries each action wrote, by action id.
    async fn count_ban_entries_of_actions(
        &self,
        conn: Conn<'_>,
        action_ids: &[String],
    ) -> Result<HashMap<String, i64>, DbError>;
    /// False when the action already has an appeal.
    async fn create_appeal(&self, conn: Conn<'_>, a: &Appeal) -> Result<bool, DbError>;
    async fn appeal_by_id(&self, conn: Conn<'_>, id: &str) -> Result<Option<Appeal>, DbError>;
    async fn appeal_by_action(
        &self,
        conn: Conn<'_>,
        action_id: &str,
    ) -> Result<Option<Appeal>, DbError>;
    /// Pending oldest first, decided newest first.
    async fn appeals_by_status(
        &self,
        conn: Conn<'_>,
        status: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<Appeal>, DbError>;
    /// Closes a PENDING appeal; false when someone decided it first.
    async fn decide_appeal(
        &self,
        conn: Conn<'_>,
        id: &str,
        status: &str,
        note: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    /// Takes or refreshes the claim in one statement; false when someone else holds a live one.
    async fn take_claim(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_id: &str,
        moderator_id: &str,
        expires: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    async fn release_claim(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_id: &str,
        moderator_id: &str,
    ) -> Result<(), DbError>;
    async fn drop_claims(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_ids: &[String],
    ) -> Result<(), DbError>;
    async fn live_claims(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_ids: &[String],
        now: DateTime<Utc>,
    ) -> Result<Vec<ClaimRow>, DbError>;
    async fn count_live_claims(
        &self,
        conn: Conn<'_>,
        moderator_id: &str,
        now: DateTime<Utc>,
    ) -> Result<i64, DbError>;
    /// Deletes the claims that expired before `now`.
    async fn sweep_claims(&self, conn: Conn<'_>, now: DateTime<Utc>) -> Result<(), DbError>;
    /// The size of the appeal queue (MOD-92).
    async fn pending_appeals(&self, conn: Conn<'_>) -> Result<i64, DbError>;
}

/// The account state and sessions of members (users and auth).
#[async_trait]
pub trait Accounts: Send + Sync {
    /// `None` when the member does not exist (or is purged).
    async fn state(&self, conn: Conn<'_>, user_id: &str) -> Result<Option<MemberState>, AppError>;
    /// Sets the status and `suspended_until`; a member pending deletion keeps the status kept for
    /// restore (ACC-62).
    async fn set_status(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        to: &Transition,
    ) -> Result<(), AppError>;
    async fn identity_values(&self, user_id: &str) -> Result<Vec<IdentityValue>, AppError>;
    /// Ids of the members whose suspension ended before `now`.
    async fn expired_suspensions(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<String>, AppError>;
    async fn revoke_sessions(&self, user_id: &str) -> Result<(), AppError>;
    /// The account facts of the members that exist, by id.
    async fn states(&self, user_ids: &[String]) -> Result<HashMap<String, MemberInfo>, AppError>;
}

/// What the appeal queue and the sign-in offer read of a member.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberInfo {
    pub name: Option<String>,
    pub status: String,
    pub email: String,
    pub locale: String,
    pub suspended_until: Option<DateTime<Utc>>,
}

/// The reports of the safety module.
#[async_trait]
pub trait Reports: Send + Sync {
    /// For each member, its newest `per_member` reports with their evidence counts.
    async fn reports_about(
        &self,
        user_ids: &[String],
        per_member: i64,
    ) -> Result<Vec<ReportSummary>, AppError>;
    /// The reports of `statuses` (and `reason` when not empty), in the MOD-31 order.
    async fn report_queue(
        &self,
        conn: Conn<'_>,
        statuses: &[String],
        reason: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError>;
    async fn report(&self, conn: Conn<'_>, id: &str) -> Result<Option<ReportRow>, AppError>;
    /// The other reports against `reported_id`, newest first.
    async fn reports_of_target(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
        except_id: &str,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError>;
    async fn reports_by(
        &self,
        conn: Conn<'_>,
        reporter_id: &str,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError>;
    /// The OPEN and IN_REVIEW reports against `reported_id`.
    async fn open_reports_of_target(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
    ) -> Result<Vec<ReportRow>, AppError>;
    async fn close_reports(
        &self,
        conn: Conn<'_>,
        ids: &[String],
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), AppError>;
    /// Closes one open report; false when it was no longer open.
    async fn close_report(
        &self,
        conn: Conn<'_>,
        id: &str,
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, AppError>;
    async fn count_open_reports(&self, conn: Conn<'_>, reported_id: &str) -> Result<i64, AppError>;
    async fn target_stats(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, TargetStat>, AppError>;
    async fn snapshots(
        &self,
        conn: Conn<'_>,
        report_id: &str,
    ) -> Result<Vec<SnapshotRow>, AppError>;
    async fn counts(&self, conn: Conn<'_>) -> Result<ReportCounts, AppError>;
}

/// The staff accounts (admin): moderators carry no name, the console shows their email.
#[async_trait]
pub trait Staff: Send + Sync {
    async fn emails(&self, ids: &[String]) -> Result<HashMap<String, String>, AppError>;
}

/// The member flags (safety).
#[async_trait]
pub trait Flags: Send + Sync {
    /// Closes the open flag of the type; false when none was open.
    async fn resolve_flag(
        &self,
        user_id: &str,
        typ: &str,
        resolution: &str,
    ) -> Result<bool, AppError>;
    /// The unresolved flags (of `typ` when not empty), urgent first, then oldest.
    async fn flag_queue(
        &self,
        conn: Conn<'_>,
        typ: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<FlagRow>, AppError>;
    async fn flag(&self, conn: Conn<'_>, id: &str) -> Result<Option<FlagRow>, AppError>;
    async fn flags_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<FlagRow>, AppError>;
    async fn resolve_flag_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
        resolution: &str,
        at: DateTime<Utc>,
    ) -> Result<(), AppError>;
}

/// The modules whose data the use cases read, as adapters.
#[derive(Clone)]
pub struct Consumers {
    pub accounts: Arc<dyn Accounts>,
    pub staff: Arc<dyn Staff>,
    pub flags: Arc<dyn Flags>,
    pub reports: Arc<dyn Reports>,
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub jobs: Arc<dyn Queue>,
    pub events: Arc<dyn Publisher>,
    pub audit: Arc<dyn AuditWriter>,
    pub guards: Arc<Guards>,
    /// `BAN_LIST_SECRET`, the HMAC key of the ban list.
    pub ban_secret: Vec<u8>,
    pub cache: Arc<dyn oxb_infra_cache::Cache>,
    pub limiter: Arc<dyn oxb_infra_ratelimit::Limiter>,
    pub mail: Arc<oxb_infra_mailer::TemplatedMailer>,
    /// `PUBLIC_WEB_URL`, the base of the links in mails.
    pub web_url: String,
    /// Signs the evidence images of a report case.
    pub storage: Arc<dyn oxb_infra_storage::ObjectStore>,
    pub consumers: Consumers,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    events: Arc<dyn Publisher>,
    audit: Arc<dyn AuditWriter>,
    guards: Arc<Guards>,
    ban_secret: Vec<u8>,
    cache: Arc<dyn oxb_infra_cache::Cache>,
    limiter: Arc<dyn oxb_infra_ratelimit::Limiter>,
    mail: Arc<oxb_infra_mailer::TemplatedMailer>,
    web_url: String,
    storage: Arc<dyn oxb_infra_storage::ObjectStore>,
    consumers: Consumers,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            repo: c.repo,
            db: c.db,
            clock: c.clock,
            jobs: c.jobs,
            events: c.events,
            audit: c.audit,
            guards: c.guards,
            ban_secret: c.ban_secret,
            cache: c.cache,
            limiter: c.limiter,
            mail: c.mail,
            web_url: c.web_url,
            storage: c.storage,
            consumers: c.consumers,
        }
    }

    /// Refuses with 403 `PERMISSION_REQUIRED` unless the staff role grants `permission`.
    pub fn require(
        &self,
        admin: &AdminPrincipal,
        permission: PermissionKey,
    ) -> Result<(), AppError> {
        if oxb_mod_admin_port::grants(&admin.role, permission) {
            Ok(())
        } else {
            Err(AppError::forbidden(codes::PERMISSION_REQUIRED, ""))
        }
    }
}

/// Gives the `MemberAuth` and `AdminAuth` extractors the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
