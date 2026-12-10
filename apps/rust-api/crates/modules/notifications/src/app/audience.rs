//! MKT-9 + MKT-8, the step the audience count and the dispatch share: the members of a segment who
//! may get marketing mail right now, before the frequency cap. The account side (users) comes from
//! the provider one page at a time; consent and suppression are this module's tables.

use chrono::{DateTime, Duration, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::CampaignSegment;
use oxb_mod_users_port::notifications::{MailAudienceMember, MailAudienceQuery};

use super::{UseCases, email_hash};
use crate::domain::constants::{DISPATCH_BATCH, UNFINISHED_AFTER_HOURS};

/// The user-side filter of a segment at `now`.
pub fn audience_query(segment: CampaignSegment, now: DateTime<Utc>) -> MailAudienceQuery {
    match segment {
        CampaignSegment::Inactive14Days => MailAudienceQuery {
            inactive_before: Some(now - Duration::days(14)),
            ..MailAudienceQuery::default()
        },
        CampaignSegment::Inactive30Days => MailAudienceQuery {
            inactive_before: Some(now - Duration::days(30)),
            ..MailAudienceQuery::default()
        },
        CampaignSegment::OnboardingUnfinished => MailAudienceQuery {
            onboarding_created_before: Some(now - Duration::hours(UNFINISHED_AFTER_HOURS)),
            ..MailAudienceQuery::default()
        },
        CampaignSegment::AllOptedIn => MailAudienceQuery::default(),
    }
}

impl UseCases {
    /// Up to `limit` eligible members with an id above `after_id`, in id order; fewer than `limit`
    /// means the segment has no more.
    pub async fn audience_page(
        &self,
        segment: CampaignSegment,
        after_id: &str,
        limit: usize,
    ) -> Result<Vec<MailAudienceMember>, AppError> {
        let q = audience_query(segment, self.clock.now());
        let scan = i64::try_from(DISPATCH_BATCH).unwrap_or(i64::MAX);
        let mut out: Vec<MailAudienceMember> = Vec::new();
        let mut cursor = after_id.to_owned();
        while out.len() < limit {
            let scanned = self
                .consumers
                .members
                .mail_audience(&q, &cursor, scan)
                .await?;
            let Some(last) = scanned.last() else { break };
            cursor = last.id.clone();
            let full = scanned.len() >= DISPATCH_BATCH;
            out.extend(self.eligible(scanned).await?);
            if !full {
                break;
            }
        }
        out.truncate(limit);
        Ok(out)
    }

    /// The whole audience of a segment.
    pub(super) async fn audience_count(&self, segment: CampaignSegment) -> Result<usize, AppError> {
        let (mut n, mut after) = (0, String::new());
        loop {
            let batch = self.audience_page(segment, &after, DISPATCH_BATCH).await?;
            n += batch.len();
            match batch.last() {
                Some(last) if batch.len() >= DISPATCH_BATCH => after = last.id.clone(),
                _ => return Ok(n),
            }
        }
    }

    /// Keeps the scanned members who opted in and whose address is not suppressed.
    async fn eligible(
        &self,
        scanned: Vec<MailAudienceMember>,
    ) -> Result<Vec<MailAudienceMember>, AppError> {
        let ids: Vec<String> = scanned.iter().map(|m| m.id.clone()).collect();
        let hashes: Vec<String> = scanned.iter().map(|m| email_hash(&m.email)).collect();
        let opted = self.deliveries.opted_in(self.db.conn(), &ids).await?;
        let suppressed = self
            .deliveries
            .suppressed_among(self.db.conn(), &hashes)
            .await?;
        Ok(scanned
            .into_iter()
            .zip(hashes)
            .filter(|(m, h)| opted.contains(&m.id) && !suppressed.contains(h))
            .map(|(m, _)| m)
            .collect())
    }
}
