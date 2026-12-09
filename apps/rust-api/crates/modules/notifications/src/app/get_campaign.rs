//! `adminCampaign`: one campaign with its stats.

use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::campaign::CampaignView;

impl UseCases {
    /// The campaign, or 400 `CAMPAIGN_NOT_FOUND`.
    pub async fn admin_campaign(&self, id: &str) -> Result<CampaignView, AppError> {
        self.campaign_view(id).await
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{codes, ids};

    #[tokio::test]
    async fn get_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        // an unknown or malformed id is CAMPAIGN_NOT_FOUND
        for id in [ids::new_string(), "nope".to_owned(), String::new()] {
            let e = h.cases.admin_campaign(&id).await.unwrap_err();
            assert_eq!(
                (e.status(), e.code()),
                (400, codes::CAMPAIGN_NOT_FOUND),
                "{id:?}"
            );
        }
        // a known one carries its delivery counts
        let c = h.campaign(CampaignStatus::Sending).await;
        let v = h.cases.admin_campaign(&c.id).await.unwrap();
        assert_eq!(v.campaign.id, c.id);
        assert_eq!(v.stats.recipients, 0);
        h.delivery(&c, &ids::new_string(), "QUEUED").await;
        h.delivery(&c, &ids::new_string(), "SENT").await;
        h.delivery(&c, &ids::new_string(), "SENT").await;
        h.delivery(&c, &ids::new_string(), "SKIPPED").await;
        h.delivery(&c, &ids::new_string(), "FAILED").await;
        let s = h.cases.admin_campaign(&c.id).await.unwrap().stats;
        assert_eq!(
            (
                s.recipients,
                s.queued,
                s.sent,
                s.skipped,
                s.failed,
                s.opened
            ),
            (5, 1, 2, 1, 1, 0)
        );
    }
}
