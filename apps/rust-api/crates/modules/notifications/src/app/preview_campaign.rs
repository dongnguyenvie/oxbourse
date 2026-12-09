//! `adminCampaignPreview` (MKT-13): renders a campaign without sending it.

use oxb_kernel_core::AppError;

use super::UseCases;
use super::campaign_props::campaign_props;
use super::unsubscribe::sign_unsubscribe_token;

/// The rendered email in one locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignPreview {
    pub subject: String,
    pub html: String,
}

impl UseCases {
    /// Renders the campaign in `locale`.
    pub async fn admin_campaign_preview(
        &self,
        id: &str,
        locale: &str,
    ) -> Result<CampaignPreview, AppError> {
        let c = self.find_campaign(id).await?;
        let token =
            sign_unsubscribe_token(&self.marketing.unsubscribe_secret, &format!("test-{id}"));
        let r = self
            .mail
            .renderer()
            .render(
                "marketing-campaign",
                &campaign_props(&self.marketing, &c, locale, "", &token),
            )
            .map_err(AppError::internal)?;
        Ok(CampaignPreview {
            subject: r.subject,
            html: r.html,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{codes, ids};

    #[tokio::test]
    async fn preview_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let c = h.campaign(CampaignStatus::Draft).await;
        let en = h.cases.admin_campaign_preview(&c.id, "en").await.unwrap();
        let vi = h.cases.admin_campaign_preview(&c.id, "vi").await.unwrap();
        // the subject is the localized one with {firstName} read as a stranger
        assert_eq!(en.subject, "Hello there");
        assert_eq!(vi.subject, "Chào bạn");
        assert!(en.html.contains("Body en") && vi.html.contains("Body vi"));
        // the unsubscribe link carries an inert test token, /vi-prefixed for vi
        assert!(en.html.contains("https://app.test/unsubscribe?token="));
        assert!(vi.html.contains("https://app.test/vi/unsubscribe?token="));
        // nothing was sent
        assert!(h.mailer.sent().is_empty());

        // an unknown campaign is CAMPAIGN_NOT_FOUND
        let e = h
            .cases
            .admin_campaign_preview(&ids::new_string(), "en")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::CAMPAIGN_NOT_FOUND);
    }
}
