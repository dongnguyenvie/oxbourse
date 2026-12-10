//! `adminTestSendCampaign` (MKT-13): to the admin's own address, `[TEST]` subject, inert
//! unsubscribe link, no stats.

use oxb_infra_mailer::Message;
use oxb_kernel_core::AppError;
use serde_json::json;

use super::UseCases;
use super::campaign::AdminMeta;
use super::campaign_props::campaign_props;
use super::unsubscribe::sign_unsubscribe_token;
use crate::domain::campaign::AUDIT_ACTION_TEST_SEND;
use crate::domain::errors::no_test_recipient;

impl UseCases {
    /// Sends the campaign to the admin.
    pub async fn admin_test_send_campaign(
        &self,
        actor_id: &str,
        id: &str,
        locale: &str,
        meta: AdminMeta,
    ) -> Result<(), AppError> {
        let c = self.find_campaign(id).await?;
        let to = self
            .consumers
            .admins
            .admin_email(actor_id)
            .await?
            .filter(|e| !e.is_empty())
            .ok_or_else(no_test_recipient)?;
        let token =
            sign_unsubscribe_token(&self.marketing.unsubscribe_secret, &format!("test-{id}"));
        let mut props = campaign_props(&self.marketing, &c, locale, "", &token);
        let subject = props
            .get("subject")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        props.insert("subject".into(), format!("[TEST] {subject}").into());
        let r = self
            .mail
            .renderer()
            .render("marketing-campaign", &props)
            .map_err(AppError::internal)?;
        self.mailer
            .send(&Message {
                from: self.marketing.from.clone(),
                to: vec![to],
                subject: r.subject,
                html: r.html,
                text: r.text,
                ..Message::default()
            })
            .await
            .map_err(AppError::internal)?;
        self.audit_campaign(
            actor_id,
            AUDIT_ACTION_TEST_SEND,
            id,
            None,
            json!({ "locale": locale }),
            &meta,
        )
        .await?;
        Ok(())
    }
}
