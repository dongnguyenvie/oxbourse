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
        .await;
        self.campaign_view(&campaign.id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use crate::domain::campaign::AUDIT_ENTITY_CAMPAIGN;
    use oxb_kernel_core::enums::CampaignSegment;

    pub fn content(name: &str) -> CampaignContentRequest {
        CampaignContentRequest {
            name: name.into(),
            segment: CampaignSegment::AllOptedIn,
            subject_en: "Subject en".into(),
            subject_vi: "Subject vi".into(),
            preview_en: String::new(),
            preview_vi: String::new(),
            body_en: "Body en".into(),
            body_vi: "Body vi".into(),
            cta_label_en: String::new(),
            cta_label_vi: String::new(),
            cta_url: String::new(),
        }
    }

    #[tokio::test]
    async fn create_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let actor = ids::new_string();
        let mut input = content("  Spring  ");
        input.subject_en = "  Hello  ".into();
        input.cta_label_en = "   ".into();
        input.cta_url = " https://app.test/go ".into();
        let v = h
            .cases
            .admin_create_campaign(&actor, input, AdminMeta::default())
            .await
            .unwrap();
        let c = &v.campaign;
        // stored trimmed, a DRAFT created by the actor, blank call-to-action columns NULL
        assert_eq!(c.name, "Spring");
        assert_eq!(c.subject_en, "Hello");
        assert_eq!(c.status, CampaignStatus::Draft);
        assert_eq!(c.created_by_id.as_deref(), Some(actor.as_str()));
        assert_eq!(c.cta_label_en, None);
        assert_eq!(c.cta_label_vi, None);
        assert_eq!(c.cta_url.as_deref(), Some("https://app.test/go"));
        assert_eq!(v.stats.recipients, 0);
        // read back from the table
        let stored = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(&stored.name, "Spring");
        assert_eq!(stored.cta_label_vi, None);

        // one audit row campaign.create
        let ev = h.audit.events();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "campaign.create");
        assert_eq!(ev[0].entity_type, AUDIT_ENTITY_CAMPAIGN);
        assert_eq!(ev[0].entity_id.as_deref(), Some(c.id.as_str()));
        assert_eq!(ev[0].actor_id.map(|u| u.to_string()), Some(actor));
        assert!(ev[0].before_state.is_none());
    }
}
