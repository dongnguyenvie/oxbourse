//! `adminCancelCampaign` (MKT-11): a scheduled campaign goes back to draft; a draft is cancelled
//! for good.

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::CampaignStatus;
use serde_json::json;

use super::UseCases;
use super::campaign::{AdminMeta, Transition};
use crate::domain::campaign::{AUDIT_ACTION_CANCEL, CampaignView};
use crate::domain::errors::campaign_not_editable;

impl UseCases {
    /// Cancels the campaign.
    pub async fn admin_cancel_campaign(
        &self,
        actor_id: &str,
        id: &str,
        meta: AdminMeta,
    ) -> Result<CampaignView, AppError> {
        let c = self.find_campaign(id).await?;
        let next = match c.status {
            CampaignStatus::Scheduled => CampaignStatus::Draft,
            CampaignStatus::Draft => CampaignStatus::Cancelled,
            _ => return Err(campaign_not_editable()),
        };
        if let Some(job_id) = &c.dispatch_job_id {
            // The dispatch re-checks the status, so a job that cannot be removed does nothing anyway.
            if let Err(e) = self.jobs.cancel(job_id).await {
                tracing::warn!(campaign = id, error = %e, "campaign job not removed");
            }
        }
        let won = self
            .campaigns
            .transition(
                self.db.conn(),
                id,
                c.status,
                &Transition {
                    to: next,
                    scheduled_at: (next == CampaignStatus::Draft).then_some(None),
                    dispatch_job_id: Some(None),
                    finished_at: None,
                    now: self.clock.now(),
                },
            )
            .await?;
        if !won {
            return Err(campaign_not_editable());
        }
        self.audit_campaign(
            actor_id,
            AUDIT_ACTION_CANCEL,
            id,
            Some(json!({ "status": c.status.as_str() })),
            json!({ "status": next.as_str() }),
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
    use chrono::TimeDelta;
    use oxb_kernel_core::{codes, ids};

    #[tokio::test]
    async fn cancel_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let actor = ids::new_string();
        let cancel = |id: String| {
            let h = &h;
            let actor = actor.clone();
            async move {
                h.cases
                    .admin_cancel_campaign(&actor, &id, AdminMeta::default())
                    .await
            }
        };

        // DRAFT goes to CANCELLED
        let draft = h.campaign(CampaignStatus::Draft).await;
        let v = cancel(draft.id.clone()).await.unwrap();
        assert_eq!(v.campaign.status, CampaignStatus::Cancelled);

        // SENDING / SENT / CANCELLED are CAMPAIGN_NOT_EDITABLE
        for status in [
            CampaignStatus::Sending,
            CampaignStatus::Sent,
            CampaignStatus::Cancelled,
        ] {
            let c = h.campaign(status).await;
            let e = cancel(c.id).await.unwrap_err();
            assert_eq!(e.code(), codes::CAMPAIGN_NOT_EDITABLE, "{status:?}");
        }
        assert!(h.queue.cancelled.lock().unwrap().is_empty());

        // SCHEDULED goes back to DRAFT, clears scheduled_at and the job, and the queued dispatch
        // is cancelled
        let c = h.campaign(CampaignStatus::Draft).await;
        let at = h.now() + TimeDelta::hours(2);
        let sched = h
            .cases
            .admin_schedule_campaign(&actor, &c.id, at, AdminMeta::default())
            .await
            .unwrap();
        let job = sched.campaign.dispatch_job_id.clone().unwrap();
        assert_eq!(sched.campaign.scheduled_at, Some(at));
        let v = cancel(c.id.clone()).await.unwrap();
        assert_eq!(v.campaign.status, CampaignStatus::Draft);
        assert_eq!(v.campaign.scheduled_at, None);
        assert_eq!(v.campaign.dispatch_job_id, None);
        assert_eq!(h.queue.cancelled.lock().unwrap().as_slice(), [job]);

        // the audit trail: schedule, then the cancel with before and after status
        let last = h.audit.events().pop().unwrap();
        assert_eq!(last.action, "campaign.cancel");
        assert_eq!(
            last.before_state,
            Some(serde_json::json!({"status": "SCHEDULED"}))
        );
        assert_eq!(
            last.after_state,
            Some(serde_json::json!({"status": "DRAFT"}))
        );
    }
}
