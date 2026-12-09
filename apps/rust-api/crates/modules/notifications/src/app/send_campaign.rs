//! Job `marketing.send` (MKT-8, MKT-10, MKT-14, MKT-16): one email to one member, after every check
//! is run again at send time.

use oxb_infra_mailer::Message;
use oxb_infra_queue::{Job, JobError};
use oxb_kernel_core::ids;
use oxb_mod_users_port::notifications::MailMember;

use super::UseCases;
use super::campaign_props::{campaign_props, query_escape};
use super::unsubscribe::sign_unsubscribe_token;
use super::{email_hash, retry};
use crate::domain::campaign::{DELIVERY_FAILED, DELIVERY_QUEUED, DELIVERY_SKIPPED};
use crate::domain::constants::FREQUENCY_CAP_DAYS;
use crate::domain::jobs::{SEND_ATTEMPTS, SendPayload};

/// The account states that may get marketing mail.
const MAILABLE: [&str; 4] = ["ONBOARDING", "ACTIVE", "PAUSED", "HIDDEN"];

fn mailable(m: &MailMember) -> bool {
    m.is_active
        && m.deleted_at.is_none()
        && !m.email.to_lowercase().ends_with(".invalid")
        && MAILABLE.contains(&m.status.as_str())
}

impl UseCases {
    /// Sends the delivery, or settles it as skipped / failed.
    pub async fn run_send_campaign(&self, p: SendPayload, job: &Job) -> Result<(), JobError> {
        let conn = self.db.conn();
        let Some(d) = self
            .deliveries
            .find_delivery(conn, &p.delivery_id)
            .await
            .map_err(retry)?
        else {
            return Ok(());
        };
        // Already settled (a retry after the mail went out, or a cancelled campaign).
        if d.status != DELIVERY_QUEUED {
            return Ok(());
        }
        let Some(c) = self
            .campaigns
            .find_campaign(self.db.conn(), &d.campaign_id)
            .await
            .map_err(retry)?
        else {
            return Ok(());
        };
        let members = self
            .consumers
            .members
            .mail_members(std::slice::from_ref(&d.user_id))
            .await
            .map_err(retry)?;
        let Some(m) = members.get(&d.user_id).filter(|m| mailable(m)) else {
            return self.settle(&d.id, &d.campaign_id, DELIVERY_SKIPPED).await;
        };
        let consent = self
            .consents
            .consent(self.db.conn(), &d.user_id)
            .await
            .map_err(retry)?;
        if !consent.is_some_and(|c| c.opt_in) {
            return self.settle(&d.id, &d.campaign_id, DELIVERY_SKIPPED).await;
        }
        if self
            .deliveries
            .is_suppressed(self.db.conn(), &email_hash(&m.email))
            .await
            .map_err(retry)?
        {
            return self.settle(&d.id, &d.campaign_id, DELIVERY_SKIPPED).await;
        }
        let since = self.clock.now() - chrono::Duration::days(FREQUENCY_CAP_DAYS);
        if self
            .deliveries
            .sent_since(self.db.conn(), &d.user_id, since, &d.id)
            .await
            .map_err(retry)?
        {
            return self.settle(&d.id, &d.campaign_id, DELIVERY_SKIPPED).await;
        }

        let token = sign_unsubscribe_token(&self.marketing.unsubscribe_secret, &d.user_id);
        let props = campaign_props(
            &self.marketing,
            &c,
            &d.locale,
            m.first_name.as_deref().unwrap_or(""),
            &token,
        );
        let rendered = self
            .mail
            .renderer()
            .render("marketing-campaign", &props)
            .map_err(|e| JobError::retry(e.to_string()))?;
        let domain = self
            .marketing
            .from
            .rsplit('@')
            .next()
            .unwrap_or_default()
            .trim_end_matches('>')
            .to_owned();
        let message_id = format!("{}@{domain}", ids::new_string());
        let mut msg = Message {
            from: self.marketing.from.clone(),
            to: vec![m.email.clone()],
            subject: rendered.subject,
            html: rendered.html,
            text: rendered.text,
            ..Message::default()
        };
        msg.headers
            .insert("Message-ID".to_owned(), format!("<{message_id}>"));
        msg.headers.insert(
            "List-Unsubscribe".to_owned(),
            format!(
                "<{}/v1/email/unsubscribe?token={}>",
                self.marketing.public_api_url.trim_end_matches('/'),
                query_escape(&token)
            ),
        );
        msg.headers.insert(
            "List-Unsubscribe-Post".to_owned(),
            "List-Unsubscribe=One-Click".to_owned(),
        );
        if let Err(e) = self.mailer.send(&msg).await {
            if job.attempt >= SEND_ATTEMPTS {
                tracing::error!(delivery = %d.id, error = %e, "notifications: campaign mail failed for good");
                return self.settle(&d.id, &d.campaign_id, DELIVERY_FAILED).await;
            }
            return Err(JobError::retry(e.to_string()));
        }
        self.deliveries
            .mark_sent(
                self.db.conn(),
                &d.id,
                &message_id,
                &d.locale,
                self.clock.now(),
            )
            .await
            .map_err(retry)?;
        self.finish_if_done(&d.campaign_id).await
    }

    async fn settle(&self, id: &str, campaign_id: &str, status: &str) -> Result<(), JobError> {
        self.deliveries
            .settle_delivery(self.db.conn(), id, status)
            .await
            .map_err(retry)?;
        self.finish_if_done(campaign_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::{Harness, member};
    use crate::app::{ConsentRepository, DeliveryRepository, Suppression};
    use crate::domain::campaign::Campaign;
    use crate::infra::PgStore;
    use chrono::{Duration, Utc};
    use oxb_kernel_core::enums::CampaignStatus;
    use std::sync::atomic::Ordering;

    fn job(attempt: u32) -> Job {
        Job {
            id: "j".into(),
            name: "marketing.send".into(),
            payload: serde_json::Value::Null,
            attempt,
            enqueued_at: Utc::now(),
        }
    }

    /// A SENDING campaign, a mailable opted-in member and a QUEUED delivery to them.
    async fn ready(h: &Harness) -> (Campaign, String, String, String) {
        let c = h.campaign(CampaignStatus::Sending).await;
        let uid = ids::new_string();
        let email = format!("{uid}@send.dev");
        h.world
            .members
            .lock()
            .unwrap()
            .insert(uid.clone(), member(&uid, &email, "en"));
        h.opt_in(&uid).await;
        let d = h.delivery(&c, &uid, "QUEUED").await;
        (c, uid, email, d.id)
    }

    async fn status(h: &Harness, delivery: &str) -> String {
        PgStore
            .find_delivery(h.db.conn(), delivery)
            .await
            .unwrap()
            .unwrap()
            .status
    }

    async fn run(h: &Harness, delivery: &str, attempt: u32) -> Result<(), JobError> {
        h.cases
            .run_send_campaign(
                SendPayload {
                    delivery_id: delivery.to_owned(),
                },
                &job(attempt),
            )
            .await
    }

    #[tokio::test]
    async fn send_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };

        // an unknown delivery is nothing to do
        run(&h, &ids::new_string(), 1).await.unwrap();

        // skipped: no consent, suppressed address, inactive / deleted / .invalid / banned member
        let (_, uid, _, d) = ready(&h).await;
        h.world.members.lock().unwrap().remove(&uid);
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SKIPPED");

        let (_, uid, _, d) = ready(&h).await;
        h.cases
            .set_marketing_consent(
                &uid,
                false,
                oxb_kernel_core::enums::MarketingConsentSource::Settings,
                &crate::app::Meta::default(),
            )
            .await
            .unwrap();
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SKIPPED");

        let (_, _, email, d) = ready(&h).await;
        PgStore
            .add_suppression(
                h.db.conn(),
                &Suppression {
                    email_hash: email_hash(&email),
                    reason: "COMPLAINT".into(),
                    created_at: h.now(),
                },
            )
            .await
            .unwrap();
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SKIPPED");

        type Edit = fn(&mut MailMember);
        let edits: [Edit; 4] = [
            |m| m.is_active = false,
            |m| m.deleted_at = Some(Utc::now()),
            |m| m.email = format!("x{}@gone.invalid", m.id),
            |m| m.status = "BANNED".into(),
        ];
        for edit in edits {
            let (_, uid, _, d) = ready(&h).await;
            edit(h.world.members.lock().unwrap().get_mut(&uid).unwrap());
            run(&h, &d, 1).await.unwrap();
            assert_eq!(status(&h, &d).await, "SKIPPED");
        }
        assert!(h.mailer.sent().is_empty());

        // inside the 7-day frequency cap: skipped; outside it: sent
        let (_, uid, _, d) = ready(&h).await;
        let other = h.campaign(CampaignStatus::Sent).await;
        let prior = h.delivery(&other, &uid, "QUEUED").await;
        PgStore
            .mark_sent(
                h.db.conn(),
                &prior.id,
                "m@x",
                "en",
                h.now() - Duration::days(6),
            )
            .await
            .unwrap();
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SKIPPED");
        let (_, uid, _, d) = ready(&h).await;
        let other = h.campaign(CampaignStatus::Sent).await;
        let prior = h.delivery(&other, &uid, "QUEUED").await;
        PgStore
            .mark_sent(
                h.db.conn(),
                &prior.id,
                "m@x",
                "en",
                h.now() - Duration::days(8),
            )
            .await
            .unwrap();
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SENT");
        h.mailer.fail.store(false, Ordering::SeqCst);
    }

    #[tokio::test]
    async fn send_campaign_mail_and_failures() {
        let Some(h) = Harness::with_db() else { return };

        // sent: the member's copy with Message-ID, List-Unsubscribe and One-Click headers
        let (c, uid, email, d) = ready(&h).await;
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SENT");
        let sent = h.mailer.to(&email);
        assert_eq!(sent.len(), 1);
        let m = &sent[0];
        assert_eq!(m.from, "Boilerplate <news@test.dev>");
        assert_eq!(m.subject, "Hello Ann");
        let token = sign_unsubscribe_token("unsub-secret-unit-tests", &uid);
        let stored = PgStore
            .find_delivery(h.db.conn(), &d)
            .await
            .unwrap()
            .unwrap();
        let mid = stored.message_id.unwrap();
        assert!(mid.ends_with("@test.dev"));
        assert_eq!(m.headers["Message-ID"], format!("<{mid}>"));
        assert_eq!(
            m.headers["List-Unsubscribe"],
            format!(
                "<https://api.test/v1/email/unsubscribe?token={}>",
                query_escape(&token)
            )
        );
        assert_eq!(
            m.headers["List-Unsubscribe-Post"],
            "List-Unsubscribe=One-Click"
        );
        // the last QUEUED delivery settled, so the campaign is SENT
        assert_eq!(
            h.cases.find_campaign(&c.id).await.unwrap().status,
            CampaignStatus::Sent
        );
        // a repeat of a settled delivery sends nothing
        run(&h, &d, 2).await.unwrap();
        assert_eq!(h.mailer.to(&email).len(), 1);

        // a send error retries until attempt 5, then the delivery is FAILED
        let (_, _, email, d) = ready(&h).await;
        h.mailer.fail.store(true, Ordering::SeqCst);
        for attempt in 1..SEND_ATTEMPTS {
            assert!(run(&h, &d, attempt).await.is_err(), "attempt {attempt}");
            assert_eq!(status(&h, &d).await, "QUEUED");
        }
        run(&h, &d, SEND_ATTEMPTS).await.unwrap();
        assert_eq!(status(&h, &d).await, "FAILED");
        h.mailer.fail.store(false, Ordering::SeqCst);
        assert!(h.mailer.to(&email).is_empty());
    }
}
