//! What every campaign use case shares: the storage contract, the staff checks, the audit write and
//! the step that finds one campaign (MKT-7..13).

use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::enums::{CampaignStatus, PermissionKey};
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::{Conn, DbError};
use oxb_kernel_http::{AdminPrincipal, GuardState, StaffCall};
use serde_json::{Value, json};
use uuid::Uuid;

use super::UseCases;
use crate::domain::campaign::{
    AUDIT_ENTITY_CAMPAIGN, Campaign, CampaignContentRequest, CampaignStats, CampaignView, Delivery,
};
use crate::domain::errors::campaign_not_found;

/// The client of a staff request, for the audit log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdminMeta {
    pub ip: String,
    pub user_agent: String,
    pub request_id: String,
}

/// What a status change writes besides the status: `Some(None)` clears a column, `None` keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub to: CampaignStatus,
    pub scheduled_at: Option<Option<DateTime<Utc>>>,
    pub dispatch_job_id: Option<Option<String>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub now: DateTime<Utc>,
}

/// The table `campaigns`.
#[async_trait]
pub trait CampaignRepository: Send + Sync {
    async fn create_campaign(&self, conn: Conn<'_>, c: &Campaign) -> Result<(), DbError>;

    async fn find_campaign(&self, conn: Conn<'_>, id: &str) -> Result<Option<Campaign>, DbError>;

    /// Campaigns newest first with an id below `after_id` (ids are time-ordered).
    async fn list_campaigns(
        &self,
        conn: Conn<'_>,
        after_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Campaign>, DbError>;

    /// The delivery counts of each campaign; a campaign without deliveries is all zero (MKT-18).
    async fn campaign_stats(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, CampaignStats>, DbError>;

    /// Replaces the content while the campaign is a DRAFT; reports whether it was.
    async fn update_content_if_draft(
        &self,
        conn: Conn<'_>,
        id: &str,
        content: &CampaignContentRequest,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    /// Applies the transition while the campaign has status `from`; reports whether it did.
    async fn transition(
        &self,
        conn: Conn<'_>,
        id: &str,
        from: CampaignStatus,
        t: &Transition,
    ) -> Result<bool, DbError>;

    /// Moves a SCHEDULED or SENDING campaign to SENDING; reports whether it did.
    async fn start_dispatch(
        &self,
        conn: Conn<'_>,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError>;

    async fn set_recipient_count(
        &self,
        conn: Conn<'_>,
        id: &str,
        n: i32,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
}

/// The table `campaign_deliveries` and the consent reads of the audience.
#[async_trait]
pub trait DeliveryRepository: Send + Sync {
    /// Inserts QUEUED deliveries, skipping the (campaign, member) pairs that exist.
    async fn create_deliveries(&self, conn: Conn<'_>, ds: &[Delivery]) -> Result<(), DbError>;

    /// The QUEUED deliveries of a campaign for these members, in member order.
    async fn queued_delivery_ids(
        &self,
        conn: Conn<'_>,
        campaign_id: &str,
        user_ids: &[String],
    ) -> Result<Vec<String>, DbError>;

    async fn find_delivery(&self, conn: Conn<'_>, id: &str) -> Result<Option<Delivery>, DbError>;

    /// Whether a SENT delivery to the member, other than `exclude_id`, is at or after `since`
    /// (MKT-10).
    async fn sent_since(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        since: DateTime<Utc>,
        exclude_id: &str,
    ) -> Result<bool, DbError>;

    /// Sets the final status of a QUEUED delivery.
    async fn settle_delivery(&self, conn: Conn<'_>, id: &str, status: &str) -> Result<(), DbError>;

    async fn mark_sent(
        &self,
        conn: Conn<'_>,
        id: &str,
        message_id: &str,
        locale: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;

    async fn count_deliveries(&self, conn: Conn<'_>, campaign_id: &str) -> Result<i64, DbError>;

    async fn count_queued(&self, conn: Conn<'_>, campaign_id: &str) -> Result<i64, DbError>;

    /// The members among `user_ids` whose consent is on.
    async fn opted_in(
        &self,
        conn: Conn<'_>,
        user_ids: &[String],
    ) -> Result<HashSet<String>, DbError>;

    /// The address hashes among `hashes` that are suppressed.
    async fn suppressed_among(
        &self,
        conn: Conn<'_>,
        hashes: &[String],
    ) -> Result<HashSet<String>, DbError>;

    async fn is_suppressed(&self, conn: Conn<'_>, email_hash: &str) -> Result<bool, DbError>;
}

impl UseCases {
    /// Refuses with 403 `PERMISSION_REQUIRED`, audited, unless the staff role grants `perm`
    /// (the one staff check, ADM-6, ENG-71).
    ///
    /// # Errors
    /// `PERMISSION_REQUIRED`.
    pub async fn permit(
        &self,
        admin: &AdminPrincipal,
        operation: &str,
        perm: PermissionKey,
        meta: &AdminMeta,
    ) -> Result<(), AppError> {
        self.guards()
            .require_permission(StaffCall {
                admin,
                operation,
                permission: perm,
                ip: &meta.ip,
                user_agent: &meta.user_agent,
                request_id: &meta.request_id,
            })
            .await
    }

    /// The campaign, or 400 `CAMPAIGN_NOT_FOUND` (a malformed id is not found too).
    pub async fn find_campaign(&self, id: &str) -> Result<Campaign, AppError> {
        if !ids::valid(id) {
            return Err(campaign_not_found());
        }
        self.campaigns
            .find_campaign(self.db.conn(), id)
            .await?
            .ok_or_else(campaign_not_found)
    }

    /// The campaign with its delivery counts.
    pub(super) async fn campaign_view(&self, id: &str) -> Result<CampaignView, AppError> {
        let campaign = self.find_campaign(id).await?;
        let mut stats = self
            .campaigns
            .campaign_stats(self.db.conn(), &[id.to_owned()])
            .await?;
        Ok(CampaignView {
            stats: stats.remove(id).unwrap_or_default(),
            campaign,
        })
    }

    /// The client columns of an audit event.
    fn audit_client(&self, meta: &AdminMeta) -> AuditEvent {
        let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        AuditEvent {
            request_id: some(&meta.request_id),
            actor_ip: some(&meta.ip),
            user_agent: some(&meta.user_agent),
            ..AuditEvent::default()
        }
    }

    /// Writes the audit event of a campaign action; a failed write is logged, never fails the
    /// action, but a row always names its actor (ENG-608): a staff id that is not a uuid fails.
    ///
    /// # Errors
    /// `INTERNAL` when `actor_id` is not a uuid.
    pub(super) async fn audit_campaign(
        &self,
        actor_id: &str,
        action: &str,
        id: &str,
        before: Option<Value>,
        after: Value,
        meta: &AdminMeta,
    ) -> Result<(), AppError> {
        let actor = Uuid::parse_str(actor_id)
            .map_err(|e| AppError::internal(format!("staff id is not a uuid: {e}")))?;
        self.write_audit(AuditEvent {
            actor_id: Some(actor),
            action: action.to_owned(),
            entity_type: AUDIT_ENTITY_CAMPAIGN.to_owned(),
            entity_id: Some(id.to_owned()),
            before_state: before,
            after_state: Some(after),
            ..self.audit_client(meta)
        })
        .await;
        Ok(())
    }

    async fn write_audit(&self, event: AuditEvent) {
        let res: Result<(), String> = async {
            let mut tx = self.db.begin().await.map_err(|e| e.to_string())?;
            self.audit
                .write(&mut tx, event)
                .await
                .map_err(|e| e.to_string())?;
            tx.commit().await.map_err(|e| e.to_string())
        }
        .await;
        if let Err(e) = res {
            tracing::error!(error = %e, "notifications: could not write the audit event");
        }
    }
}

/// The `{name, segment}` the update and create audit rows carry.
pub fn name_and_segment(name: &str, segment: oxb_kernel_core::enums::CampaignSegment) -> Value {
    json!({ "name": name, "segment": segment.as_str() })
}
