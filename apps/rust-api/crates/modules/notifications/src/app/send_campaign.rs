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
