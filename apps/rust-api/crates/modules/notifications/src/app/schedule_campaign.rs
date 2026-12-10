//! `adminScheduleCampaign` (MKT-11): queues the delayed dispatch of a DRAFT.

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use oxb_infra_queue::{EnqueueOptions, QueueExt};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::CampaignStatus;
use serde_json::json;

use super::UseCases;
use super::campaign::{AdminMeta, Transition};
use crate::domain::campaign::{AUDIT_ACTION_SCHEDULE, CampaignView};
use crate::domain::constants::MAX_SCHEDULE_AHEAD_DAYS;
use crate::domain::errors::{campaign_not_editable, invalid_schedule};
use crate::domain::jobs::{DISPATCH, DispatchPayload};

impl UseCases {
    /// Schedules the draft at `at` (now when it is a minute late or less).
    pub async fn admin_schedule_campaign(
        &self,
        actor_id: &str,
        id: &str,
        at: DateTime<Utc>,
        meta: AdminMeta,
    ) -> Result<CampaignView, AppError> {
        let c = self.find_campaign(id).await?;
        if c.status != CampaignStatus::Draft {
            return Err(campaign_not_editable());
        }
        let now = self.clock.now();
        // A minute of slack so "send now" from a slow form is not refused.
        if at < now - Duration::minutes(1) || at > now + Duration::days(MAX_SCHEDULE_AHEAD_DAYS) {
            return Err(invalid_schedule());
        }
        let job_id = format!("campaign-{id}-{}", at.timestamp_millis());
        let delay = (at - now).to_std().unwrap_or_default();
        let won = self
            .campaigns
            .transition(
                self.db.conn(),
                id,
                CampaignStatus::Draft,
                &Transition {
                    to: CampaignStatus::Scheduled,
                    scheduled_at: Some(Some(at.max(now))),
                    dispatch_job_id: Some(Some(job_id.clone())),
                    finished_at: None,
                    now,
                },
            )
            .await?;
        if !won {
            return Err(campaign_not_editable());
        }
        // Enqueue only after the DRAFT→SCHEDULED transition: a delay-0 job must find SCHEDULED.
        let enq = self
            .jobs
            .enqueue_json(
                DISPATCH,
                &DispatchPayload {
                    campaign_id: id.to_owned(),
                },
                EnqueueOptions::new().delay(delay).dedupe_id(&job_id),
            )
            .await;
        if let Err(e) = enq {
            // Put the draft back so the admin can retry.
            if let Err(undo) = self
                .campaigns
                .transition(
                    self.db.conn(),
                    id,
                    CampaignStatus::Scheduled,
                    &Transition {
                        to: CampaignStatus::Draft,
                        scheduled_at: Some(None),
                        dispatch_job_id: Some(None),
                        finished_at: None,
                        now,
                    },
                )
                .await
            {
                tracing::warn!(error = %undo, campaign_id = id, "notifications: campaign undo to draft failed (ENG-80)");
            }
            return Err(AppError::internal(e));
        }
        self.audit_campaign(
            actor_id,
            AUDIT_ACTION_SCHEDULE,
            id,
            Some(json!({ "status": c.status.as_str() })),
            json!({
                "status": CampaignStatus::Scheduled.as_str(),
                "scheduledAt": at.to_rfc3339_opts(SecondsFormat::Secs, true),
            }),
            &meta,
        )
        .await?;
        self.campaign_view(id).await
    }
}
