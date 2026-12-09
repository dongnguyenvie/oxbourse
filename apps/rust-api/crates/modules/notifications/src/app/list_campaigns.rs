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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::CampaignStatus;

    #[tokio::test]
    async fn list_campaigns_rules() {
        let Some(h) = Harness::with_db() else { return };
        // other suites share the table, so the checks are about order and paging, not content
        let mine = [
            h.campaign(CampaignStatus::Draft).await.id,
            h.campaign(CampaignStatus::Draft).await.id,
            h.campaign(CampaignStatus::Draft).await.id,
        ];
        let page = |first: i64, after: Option<String>| {
            let h = &h;
            async move { h.cases.admin_campaigns(PageInput { first, after }).await }
        };

        // newest first, a page of first + 1 rows sets hasNextPage
        let p1 = page(2, None).await.unwrap();
        assert_eq!(p1.data.len(), 2);
        assert!(p1.page_info.has_next_page);
        let ids1: Vec<_> = p1.data.iter().map(|v| v.campaign.id.clone()).collect();
        assert!(ids1[0] > ids1[1]);
        assert!(mine.iter().all(|m| m <= &ids1[0]) || ids1[0] > mine[0]);

        // the next page continues below the last id
        let p2 = page(2, p1.page_info.end_cursor.clone()).await.unwrap();
        assert!(p2.page_info.has_previous_page);
        assert!(p2.data.iter().all(|v| v.campaign.id < ids1[1]));

        // first is capped at 100
        let big = page(1000, None).await.unwrap();
        assert!(big.data.len() <= 100);

        // a bad cursor is INVALID_CURSOR, an empty id inside a good one too
        for bad in [
            "not-a-cursor".to_owned(),
            oxb_kernel_core::paging::encode(&serde_json::json!({"id": ""})).unwrap(),
        ] {
            let e = page(10, Some(bad)).await.unwrap_err();
            assert_eq!((e.status(), e.code()), (400, codes::INVALID_CURSOR));
        }
    }
}
