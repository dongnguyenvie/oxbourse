//! Job `marketing.dispatch` (MKT-8, MKT-10, MKT-11): turns a scheduled campaign into one QUEUED
//! delivery and one `marketing.send` job per eligible member, paced at `SENDS_PER_SECOND` across
//! the whole dispatch.

use oxb_infra_queue::{EnqueueOptions, JobError, QueueExt};
use oxb_kernel_core::ids;

use super::UseCases;
use super::retry;
use crate::domain::campaign::{DELIVERY_QUEUED, Delivery};
use crate::domain::constants::DISPATCH_BATCH;
use crate::domain::jobs::{DispatchPayload, SEND, SendPayload, send_delay};

impl UseCases {
    /// Runs the dispatch; running it again resumes (deliveries are unique per member).
    pub async fn run_dispatch_campaign(&self, p: DispatchPayload) -> Result<(), JobError> {
        let id = p.campaign_id;
        let now = self.clock.now();
        // A cancelled or already sent campaign is not SCHEDULED / SENDING: nothing to do.
        if !self
            .campaigns
            .start_dispatch(self.db.conn(), &id, now)
            .await
            .map_err(retry)?
        {
            return Ok(());
        }
        let Some(c) = self
            .campaigns
            .find_campaign(self.db.conn(), &id)
            .await
            .map_err(retry)?
        else {
            return Ok(());
        };
        let (mut after, mut index) = (String::new(), 0usize);
        loop {
            let page = self
                .audience_page(c.segment, &after, DISPATCH_BATCH)
                .await
                .map_err(retry)?;
            let Some(last) = page.last() else { break };
            after = last.id.clone();
            let now = self.clock.now();
            let deliveries: Vec<Delivery> = page
                .iter()
                .map(|m| Delivery {
                    id: ids::new_string(),
                    campaign_id: id.clone(),
                    user_id: m.id.clone(),
                    locale: crate::domain::normalize_locale(&m.locale).to_owned(),
                    status: DELIVERY_QUEUED.to_owned(),
                    message_id: None,
                    sent_at: None,
                    opened_at: None,
                    created_at: now,
                })
                .collect();
            self.deliveries
                .create_deliveries(self.db.conn(), &deliveries)
                .await
                .map_err(retry)?;
            let user_ids: Vec<String> = page.iter().map(|m| m.id.clone()).collect();
            let queued = self
                .deliveries
                .queued_delivery_ids(self.db.conn(), &id, &user_ids)
                .await
                .map_err(retry)?;
            for delivery_id in queued {
                self.jobs
                    .enqueue_json(
                        SEND,
                        &SendPayload {
                            delivery_id: delivery_id.clone(),
                        },
                        EnqueueOptions::new()
                            .delay(send_delay(index))
                            .dedupe_id(format!("send-{delivery_id}")),
                    )
                    .await
                    .map_err(|e| JobError::retry(e.to_string()))?;
                index += 1;
            }
            if page.len() < DISPATCH_BATCH {
                break;
            }
        }
        let total = self
            .deliveries
            .count_deliveries(self.db.conn(), &id)
            .await
            .map_err(retry)?;
        self.campaigns
            .set_recipient_count(
                self.db.conn(),
                &id,
                i32::try_from(total).unwrap_or(i32::MAX),
                self.clock.now(),
            )
            .await
            .map_err(retry)?;
        // An empty audience, or one that was all sent already, finishes here.
        self.finish_if_done(&id).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use oxb_kernel_core::enums::CampaignStatus;

    #[tokio::test]
    async fn dispatch_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let run = |h: &Harness, id: &str| {
            let cases = h.cases.clone();
            let p = DispatchPayload {
                campaign_id: id.to_owned(),
            };
            async move { cases.run_dispatch_campaign(p).await }
        };

        // a cancelled or draft campaign is left alone
        for status in [
            CampaignStatus::Cancelled,
            CampaignStatus::Draft,
            CampaignStatus::Sent,
        ] {
            let c = h.campaign(status).await;
            run(&h, &c.id).await.unwrap();
            let after = h.cases.find_campaign(&c.id).await.unwrap();
            assert_eq!(after.status, status);
        }
        assert!(h.queue.named("marketing.send").is_empty());

        // an empty audience finishes the campaign at once
        let c = h.campaign(CampaignStatus::Scheduled).await;
        run(&h, &c.id).await.unwrap();
        let done = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(
            (done.status, done.recipient_count),
            (CampaignStatus::Sent, 0)
        );

        // one QUEUED delivery and one send job per eligible member, 10 per second apart
        let c = h.campaign(CampaignStatus::Scheduled).await;
        for _ in 0..3 {
            h.audience_member(true).await;
        }
        h.audience_member(false).await;
        run(&h, &c.id).await.unwrap();
        let after = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(after.status, CampaignStatus::Sending);
        assert_eq!(after.recipient_count, 3);
        assert!(after.started_at.is_some());
        let sends = h.queue.named("marketing.send");
        assert_eq!(sends.len(), 3);
        for (i, j) in sends.iter().enumerate() {
            assert_eq!(j.opts.delay, Some(send_delay(i)));
            let id = j.payload["deliveryId"].as_str().unwrap();
            assert_eq!(
                j.opts.dedupe_id.as_deref(),
                Some(format!("send-{id}").as_str())
            );
        }
        assert_eq!(h.cases.admin_campaign(&c.id).await.unwrap().stats.queued, 3);

        // running it again resumes: no second delivery per member
        run(&h, &c.id).await.unwrap();
        let s = h.cases.admin_campaign(&c.id).await.unwrap().stats;
        assert_eq!((s.recipients, s.queued), (3, 3));
    }

    #[tokio::test]
    async fn dispatch_batches_and_paces_across_batches() {
        let Some(h) = Harness::with_db() else { return };
        let c = h.campaign(CampaignStatus::Scheduled).await;
        let n = DISPATCH_BATCH + 1;
        for _ in 0..n {
            h.audience_member(true).await;
        }
        h.cases
            .run_dispatch_campaign(DispatchPayload {
                campaign_id: c.id.clone(),
            })
            .await
            .unwrap();
        let sends = h.queue.named("marketing.send");
        assert_eq!(sends.len(), n);
        // the pace continues across the batch boundary instead of restarting
        for (i, j) in sends.iter().enumerate() {
            assert_eq!(j.opts.delay, Some(send_delay(i)), "job {i}");
        }
        let after = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(usize::try_from(after.recipient_count).unwrap(), n);
    }
}
