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
        .await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{codes, ids};

    #[tokio::test]
    async fn test_send_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let c = h.campaign(CampaignStatus::Draft).await;
        let admin = ids::new_string();

        // an admin without an address is NO_TEST_RECIPIENT, and nothing is sent or audited
        let e = h
            .cases
            .admin_test_send_campaign(&admin, &c.id, "en", AdminMeta::default())
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::NO_TEST_RECIPIENT));
        h.world
            .admins
            .lock()
            .unwrap()
            .insert(admin.clone(), String::new());
        let e = h
            .cases
            .admin_test_send_campaign(&admin, &c.id, "en", AdminMeta::default())
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::NO_TEST_RECIPIENT);
        assert!(h.mailer.sent().is_empty() && h.audit.events().is_empty());

        // an unknown campaign is CAMPAIGN_NOT_FOUND
        let e = h
            .cases
            .admin_test_send_campaign(&admin, &ids::new_string(), "en", AdminMeta::default())
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::CAMPAIGN_NOT_FOUND);

        // the mail goes to the admin's address from the marketing sender with a [TEST] subject
        h.world
            .admins
            .lock()
            .unwrap()
            .insert(admin.clone(), "boss@test.dev".into());
        h.cases
            .admin_test_send_campaign(&admin, &c.id, "vi", AdminMeta::default())
            .await
            .unwrap();
        let sent = h.mailer.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].to, vec!["boss@test.dev".to_owned()]);
        assert_eq!(sent[0].from, "Boilerplate <news@test.dev>");
        assert_eq!(sent[0].subject, "[TEST] Chào bạn");
        assert!(sent[0].html.contains("/vi/unsubscribe?token="));

        // audit campaign.test_send with the locale
        let ev = h.audit.events();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "campaign.test_send");
        assert_eq!(ev[0].after_state, Some(serde_json::json!({"locale": "vi"})));
    }
}
