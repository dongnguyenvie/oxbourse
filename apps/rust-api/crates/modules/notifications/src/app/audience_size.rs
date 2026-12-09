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
