//! The provider the notifications module reads members through (MKT-8..10, MKT-18, NTF-7). It
//! answers in the DTOs of `oxb_mod_users_port`; RB-5.3 adapts it to the trait notifications
//! declares.

use std::collections::HashMap;
use std::sync::Arc;

use oxb_kernel_core::AppError;
use oxb_mod_users_port::notifications::{
    MailAudienceMember, MailAudienceQuery, MailMember, PushMember,
};

use super::UseCases;

/// Gives the notifications module the members it mails and the MKT-9 audience of a campaign.
pub struct NotificationsReadsProvider {
    cases: Arc<UseCases>,
}

impl NotificationsReadsProvider {
    /// The provider on the use cases.
    pub fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// The member `id` when the push gate may address them: SUSPENDED, BANNED and DELETED members
    /// are absent.
    pub async fn push_member(&self, id: &str) -> Result<Option<PushMember>, AppError> {
        let rows = self
            .cases
            .repo
            .find_users(self.cases.db.conn(), &[id.to_owned()])
            .await?;
        Ok(rows
            .into_iter()
            .find(|u| !matches!(u.status.as_str(), "SUSPENDED" | "BANNED" | "DELETED"))
            .map(|u| PushMember {
                id: u.id,
                status: u.status,
                first_name: u.first_name,
                locale: u.locale,
                purged: u.purged_at.is_some(),
            }))
    }

    /// The members among `ids`, keyed by id; an unknown id is missing. One query.
    pub async fn mail_members(
        &self,
        ids: &[String],
    ) -> Result<HashMap<String, MailMember>, AppError> {
        let rows = self
            .cases
            .repo
            .mail_members(self.cases.db.conn(), ids)
            .await?;
        Ok(rows.into_iter().map(|m| (m.id.clone(), m)).collect())
    }

    /// The id of the member with this address, ignoring case.
    pub async fn mail_member_id_by_email(&self, email: &str) -> Result<Option<String>, AppError> {
        Ok(self
            .cases
            .repo
            .mail_member_id_by_email(self.cases.db.conn(), email)
            .await?)
    }

    /// The members passing the user-side part of MKT-9 for `q`, with an id above `after_id` (empty:
    /// no bound), in id order.
    pub async fn mail_audience(
        &self,
        q: &MailAudienceQuery,
        after_id: &str,
        limit: i64,
    ) -> Result<Vec<MailAudienceMember>, AppError> {
        Ok(self
            .cases
            .repo
            .mail_audience(self.cases.db.conn(), q, after_id, limit)
            .await?)
    }
}
