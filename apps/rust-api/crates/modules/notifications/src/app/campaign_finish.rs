//! Marks a campaign SENT once nothing is queued; the dispatch and the sends share it.

use oxb_infra_queue::JobError;
use oxb_kernel_core::enums::CampaignStatus;

use super::UseCases;
use super::campaign::Transition;
use super::retry;

impl UseCases {
    pub(super) async fn finish_if_done(&self, campaign_id: &str) -> Result<(), JobError> {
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

#[cfg(test)]
mod tests {
    use crate::app::DeliveryRepository;
    use crate::app::testing::Harness;
    use crate::infra::PgStore;
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::ids;

    #[tokio::test]
    async fn campaign_finish_rules() {
        let Some(h) = Harness::with_db() else { return };

        // nothing happens while a delivery is still QUEUED
        let c = h.campaign(CampaignStatus::Sending).await;
        let d = h.delivery(&c, &ids::new_string(), "QUEUED").await;
        h.cases.finish_if_done(&c.id).await.unwrap();
        let now = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(
            (now.status, now.finished_at),
            (CampaignStatus::Sending, None)
        );

        // once none is QUEUED the campaign is SENT with finished_at
        PgStore
            .settle_delivery(h.db.conn(), &d.id, "SENT")
            .await
            .unwrap();
        h.cases.finish_if_done(&c.id).await.unwrap();
        let done = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(done.status, CampaignStatus::Sent);
        assert_eq!(done.finished_at, Some(h.now()));

        // a campaign that is not SENDING is left alone
        for status in [
            CampaignStatus::Draft,
            CampaignStatus::Scheduled,
            CampaignStatus::Cancelled,
        ] {
            let c = h.campaign(status).await;
            h.cases.finish_if_done(&c.id).await.unwrap();
            let after = h.cases.find_campaign(&c.id).await.unwrap();
            assert_eq!((after.status, after.finished_at), (status, None));
        }
    }
}
