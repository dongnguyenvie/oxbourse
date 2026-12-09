//! `adminCampaigns` (ADM-34): the keyset page for the console, newest first; ids are time-ordered.

use oxb_kernel_core::{AppError, Page, PageInput, paging};
use serde::{Deserialize, Serialize};

use super::UseCases;
use crate::domain::campaign::CampaignView;
use crate::domain::constants::MAX_PAGE_SIZE;

#[derive(Debug, Serialize, Deserialize)]
struct Cursor {
    #[serde(alias = "ID")]
    id: String,
}

impl UseCases {
    /// One page of campaigns with their stats.
    pub async fn admin_campaigns(&self, input: PageInput) -> Result<Page<CampaignView>, AppError> {
        let input = PageInput {
            first: i64::try_from(input.size().min(MAX_PAGE_SIZE)).unwrap_or(i64::MAX),
            after: input.after().map(str::to_owned),
        };
        let after = match input.after() {
            Some(c) => {
                let cur: Cursor = paging::decode(c)?;
                if cur.id.is_empty() {
                    return Err(AppError::bad_request(
                        oxb_kernel_core::codes::INVALID_CURSOR,
                        "",
                    ));
                }
                Some(cur.id)
            }
            None => None,
        };
        let limit = i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX);
        let rows = self
            .campaigns
            .list_campaigns(self.db.conn(), after.as_deref(), limit)
            .await?;
        let ids: Vec<String> = rows.iter().map(|c| c.id.clone()).collect();
        let mut stats = self.campaigns.campaign_stats(self.db.conn(), &ids).await?;
        let views = rows
            .into_iter()
            .map(|campaign| CampaignView {
                stats: stats.remove(&campaign.id).unwrap_or_default(),
                campaign,
            })
            .collect();
        paging::build(views, &input, |v| Cursor {
            id: v.campaign.id.clone(),
        })
    }
}
