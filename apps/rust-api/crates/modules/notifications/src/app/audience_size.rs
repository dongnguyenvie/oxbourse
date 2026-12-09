//! `adminCampaignAudience` (MKT-8): the members a segment would reach right now.

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::CampaignSegment;

use super::UseCases;

impl UseCases {
    /// Counts the segment.
    pub async fn admin_campaign_audience(
        &self,
        segment: CampaignSegment,
    ) -> Result<usize, AppError> {
        self.audience_count(segment).await
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_kernel_core::enums::CampaignSegment;

    #[tokio::test]
    async fn audience_size_rules() {
        let Some(h) = Harness::with_db() else { return };
        assert_eq!(
            h.cases
                .admin_campaign_audience(CampaignSegment::AllOptedIn)
                .await
                .unwrap(),
            0
        );
        h.audience_member(true).await;
        h.audience_member(true).await;
        h.audience_member(false).await;
        // only the eligible members count
        assert_eq!(
            h.cases
                .admin_campaign_audience(CampaignSegment::AllOptedIn)
                .await
                .unwrap(),
            2
        );
        // a segment is a filter the account side applies
        h.cases
            .admin_campaign_audience(CampaignSegment::Inactive30Days)
            .await
            .unwrap();
        assert!(
            h.world
                .queries
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .inactive_before
                .is_some()
        );
    }
}
