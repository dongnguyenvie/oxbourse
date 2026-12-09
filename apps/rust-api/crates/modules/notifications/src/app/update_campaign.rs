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
        .await;
        self.campaign_view(id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use oxb_kernel_core::enums::{CampaignSegment, CampaignStatus};
    use oxb_kernel_core::{codes, ids};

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
    async fn update_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let actor = ids::new_string();

        // a non-draft campaign is CAMPAIGN_NOT_EDITABLE
        for status in [
            CampaignStatus::Scheduled,
            CampaignStatus::Sending,
            CampaignStatus::Sent,
        ] {
            let c = h.campaign(status).await;
            let e = h
                .cases
                .admin_update_campaign(&actor, &c.id, content("x"), AdminMeta::default())
                .await
                .unwrap_err();
            assert_eq!(
                (e.status(), e.code()),
                (400, codes::CAMPAIGN_NOT_EDITABLE),
                "{status:?}"
            );
        }
        assert!(h.audit.events().is_empty());

        // an unknown id is CAMPAIGN_NOT_FOUND
        let e = h
            .cases
            .admin_update_campaign(
                &actor,
                &ids::new_string(),
                content("x"),
                AdminMeta::default(),
            )
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::CAMPAIGN_NOT_FOUND);

        // a draft keeps its status and takes the trimmed content
        let c = h.campaign(CampaignStatus::Draft).await;
        let mut input = content("  Renamed ");
        input.segment = CampaignSegment::Inactive30Days;
        input.body_vi = "  Nội dung  ".into();
        let v = h
            .cases
            .admin_update_campaign(&actor, &c.id, input, AdminMeta::default())
            .await
            .unwrap();
        assert_eq!(v.campaign.status, CampaignStatus::Draft);
        assert_eq!(v.campaign.name, "Renamed");
        assert_eq!(v.campaign.body_vi, "Nội dung");
        assert_eq!(v.campaign.segment, CampaignSegment::Inactive30Days);

        // audit campaign.update carries before and after
        let ev = h.audit.events();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "campaign.update");
        assert_eq!(
            ev[0].before_state,
            Some(serde_json::json!({"name": "Spring", "segment": "ALL_OPTED_IN"}))
        );
        assert_eq!(
            ev[0].after_state,
            Some(serde_json::json!({"name": "Renamed", "segment": "INACTIVE_30_DAYS"}))
        );
    }
}
