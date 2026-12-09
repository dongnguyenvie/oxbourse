//! Marks a campaign SENT once nothing is queued; the dispatch and the sends share it.

use oxb_infra_queue::JobError;
use oxb_kernel_core::enums::CampaignStatus;

use super::UseCases;
use super::campaign::Transition;
use super::retry;

impl UseCases {
    pub async fn finish_if_done(&self, campaign_id: &str) -> Result<(), JobError> {
        let queued = self
            .deliveries
            .count_queued(self.db.conn(), campaign_id)
            .await
            .map_err(retry)?;
        if queued > 0 {
            return Ok(());
        }
        let now = self.clock.now();
        self.campaigns
            .transition(
                self.db.conn(),
                campaign_id,
                CampaignStatus::Sending,
                &Transition {
                    to: CampaignStatus::Sent,
                    scheduled_at: None,
                    dispatch_job_id: None,
                    finished_at: Some(now),
                    now,
                },
            )
            .await
            .map_err(retry)?;
        Ok(())
    }
}
