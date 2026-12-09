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
                tracing::warn!(error = %undo, campaign_id = id, "campaign undo to draft failed (ENG-80)");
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
        .await;
        self.campaign_view(id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use oxb_kernel_core::{codes, ids};
    use std::sync::atomic::Ordering;

    #[tokio::test]
    async fn schedule_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let actor = ids::new_string();
        let now = h.now();
        let sched = |id: String, at: DateTime<Utc>| {
            let h = &h;
            let actor = actor.clone();
            async move {
                h.cases
                    .admin_schedule_campaign(&actor, &id, at, AdminMeta::default())
                    .await
            }
        };

        // only a draft schedules
        for status in [
            CampaignStatus::Scheduled,
            CampaignStatus::Sending,
            CampaignStatus::Sent,
        ] {
            let c = h.campaign(status).await;
            let e = sched(c.id, now + Duration::hours(1)).await.unwrap_err();
            assert_eq!(e.code(), codes::CAMPAIGN_NOT_EDITABLE, "{status:?}");
        }

        // more than a minute in the past, or past 30 days ahead, is INVALID_SCHEDULE
        let c = h.campaign(CampaignStatus::Draft).await;
        for at in [now - Duration::minutes(2), now + Duration::days(31)] {
            let e = sched(c.id.clone(), at).await.unwrap_err();
            assert_eq!(
                (e.status(), e.code()),
                (400, codes::INVALID_SCHEDULE),
                "{at}"
            );
        }
        assert!(h.queue.named("marketing.dispatch").is_empty());

        // a send time inside the minute of slack is stored as now and runs at once
        let v = sched(c.id.clone(), now - Duration::seconds(30))
            .await
            .unwrap();
        assert_eq!(v.campaign.status, CampaignStatus::Scheduled);
        assert_eq!(v.campaign.scheduled_at, Some(now));
        assert_eq!(
            h.queue.named("marketing.dispatch")[0].opts.delay,
            Some(std::time::Duration::ZERO)
        );

        // the dispatch job id is campaign-<id>-<unix ms>, delayed to the send time
        let c = h.campaign(CampaignStatus::Draft).await;
        let at = now + Duration::hours(3);
        let v = sched(c.id.clone(), at).await.unwrap();
        let job_id = format!("campaign-{}-{}", c.id, at.timestamp_millis());
        assert_eq!(v.campaign.dispatch_job_id.as_deref(), Some(job_id.as_str()));
        let job = h.queue.named("marketing.dispatch").pop().unwrap();
        assert_eq!(job.opts.dedupe_id.as_deref(), Some(job_id.as_str()));
        assert_eq!(
            job.opts.delay,
            Some(std::time::Duration::from_secs(3 * 3600))
        );
        assert_eq!(job.payload, serde_json::json!({"campaignId": c.id}));
        let ev = h.audit.events().pop().unwrap();
        assert_eq!(ev.action, "campaign.schedule");

        // the campaign left DRAFT, so a second schedule loses
        let e = sched(c.id.clone(), at).await.unwrap_err();
        assert_eq!(e.code(), codes::CAMPAIGN_NOT_EDITABLE);
        assert_eq!(h.queue.named("marketing.dispatch").len(), 2);

        // a queue that is down puts the draft back, so the admin can retry
        let c = h.campaign(CampaignStatus::Draft).await;
        h.queue.fail.store(true, Ordering::SeqCst);
        let e = sched(c.id.clone(), at).await.unwrap_err();
        assert_eq!(e.status(), 500);
        let back = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(back.status, CampaignStatus::Draft);
        assert_eq!((back.scheduled_at, back.dispatch_job_id), (None, None));
    }
}
