//! `adminCreateCampaign` (MKT-7): makes a DRAFT.

use oxb_kernel_core::enums::CampaignStatus;
use oxb_kernel_core::{AppError, ids};

use super::UseCases;
use super::campaign::{AdminMeta, name_and_segment};
use crate::domain::campaign::{
    AUDIT_ACTION_CREATE, Campaign, CampaignContentRequest, CampaignView, blank,
};

impl UseCases {
    /// Saves the draft and returns it with its stats.
    pub async fn admin_create_campaign(
        &self,
        actor_id: &str,
        content: CampaignContentRequest,
        meta: AdminMeta,
    ) -> Result<CampaignView, AppError> {
        let now = self.clock.now();
        let c = content.trimmed();
        let campaign = Campaign {
            id: ids::new_string(),
            cta_label_en: blank(&c.cta_label_en),
            cta_label_vi: blank(&c.cta_label_vi),
            cta_url: blank(&c.cta_url),
            name: c.name,
            segment: c.segment,
            status: CampaignStatus::Draft,
            subject_en: c.subject_en,
            subject_vi: c.subject_vi,
            preview_en: c.preview_en,
            preview_vi: c.preview_vi,
            body_en: c.body_en,
            body_vi: c.body_vi,
            scheduled_at: None,
            started_at: None,
            finished_at: None,
            dispatch_job_id: None,
            recipient_count: 0,
            created_by_id: Some(actor_id.to_owned()),
            created_at: now,
            updated_at: now,
        };
        self.campaigns
            .create_campaign(self.db.conn(), &campaign)
            .await?;
        self.audit_campaign(
            actor_id,
            AUDIT_ACTION_CREATE,
            &campaign.id,
            None,
            name_and_segment(&campaign.name, campaign.segment),
            &meta,
        )
        .await?;
        self.campaign_view(&campaign.id).await
    }
}
