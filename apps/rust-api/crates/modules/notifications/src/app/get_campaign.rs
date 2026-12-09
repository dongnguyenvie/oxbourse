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
