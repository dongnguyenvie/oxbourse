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
