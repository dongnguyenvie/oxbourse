//! `adminUpdateCampaign` (MKT-7): changes the content of a DRAFT; the whole content is sent again.

use oxb_kernel_core::AppError;
use serde_json::json;

use super::UseCases;
use super::campaign::{AdminMeta, name_and_segment};
use crate::domain::campaign::{AUDIT_ACTION_UPDATE, CampaignContentRequest, CampaignView};
use crate::domain::errors::campaign_not_editable;

impl UseCases {
    /// Saves the content and returns the campaign.
    pub async fn admin_update_campaign(
        &self,
        actor_id: &str,
        id: &str,
        content: CampaignContentRequest,
        meta: AdminMeta,
    ) -> Result<CampaignView, AppError> {
        let current = self.find_campaign(id).await?;
        let c = content.trimmed();
        let saved = self
            .campaigns
            .update_content_if_draft(self.db.conn(), id, &c, self.clock.now())
            .await?;
        if !saved {
            return Err(campaign_not_editable());
        }
        self.audit_campaign(
            actor_id,
            AUDIT_ACTION_UPDATE,
            id,
            Some(name_and_segment(&current.name, current.segment)),
            json!({ "name": c.name, "segment": c.segment.as_str() }),
            &meta,
        )
        .await?;
        self.campaign_view(id).await
    }
}
