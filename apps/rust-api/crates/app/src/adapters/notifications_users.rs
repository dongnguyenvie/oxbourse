//! `oxb_mod_notifications` consumes the members of the users module (ENG-583): the push gate's
//! accounts and the locale of a registered token.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_notifications::{
    Accounts, MailAudienceMember, MailAudienceQuery, MailMember, MailMembers, PushAccount,
};
use oxb_mod_users::{NotificationsReadsProvider, SafetyReadsProvider, UsersModule};

/// The users reads as the notifications module's [`Accounts`].
pub struct NotificationsUsers {
    accounts: Arc<SafetyReadsProvider>,
    mail: Arc<NotificationsReadsProvider>,
}

impl NotificationsUsers {
    /// Builds the providers on their own users module: the constructors only wire structs.
    pub fn new(deps: &Deps) -> Self {
        let users = UsersModule::new(deps, crate::modules::users_consumers(deps));
        Self {
            accounts: users.safety_reads(),
            mail: users.notifications_reads(),
        }
    }
}

#[async_trait]
impl Accounts for NotificationsUsers {
    async fn account(&self, id: &str) -> Result<Option<PushAccount>, AppError> {
        let found = self.accounts.shown(&[id.to_owned()]).await?;
        Ok(found.into_iter().find(|a| a.id == id).map(|a| PushAccount {
            status: a.status,
            first_name: a.first_name,
            locale: a.locale,
            purged: a.purged,
        }))
    }

    async fn locale(&self, id: &str) -> Result<Option<String>, AppError> {
        let mut found = self.mail.mail_members(&[id.to_owned()]).await?;
        Ok(found.remove(id).map(|m| m.locale))
    }
}

#[async_trait]
impl MailMembers for NotificationsUsers {
    async fn mail_members(&self, ids: &[String]) -> Result<HashMap<String, MailMember>, AppError> {
        self.mail.mail_members(ids).await
    }

    async fn mail_member_id_by_email(&self, email: &str) -> Result<Option<String>, AppError> {
        self.mail.mail_member_id_by_email(email).await
    }

    async fn mail_audience(
        &self,
        q: &MailAudienceQuery,
        after_id: &str,
        limit: i64,
    ) -> Result<Vec<MailAudienceMember>, AppError> {
        self.mail.mail_audience(q, after_id, limit).await
    }
}
