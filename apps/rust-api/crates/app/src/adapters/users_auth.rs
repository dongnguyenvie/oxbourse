//! `oxb_mod_users` consumes the consent check and the accounts provider from the auth module
//! (ENG-583).

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::Locale;
use oxb_kernel_db::Conn;
use oxb_kernel_platform::Deps;
use oxb_mod_auth::port::{BanListQuery, OtpChallenge, UserConsent, UserIdentity, VerifiedIdentity};
use oxb_mod_auth::{AccountsProvider, ConsentProvider};
use oxb_mod_users::{Accounts, AuthPayload, ClientMeta, ConsentCheck, DeviceInput, UserSession};

use super::{AuthAppConfig, AuthUsers, NoSanctions};

/// The auth module as the users module consumes it. The consent check is built eagerly on its own
/// (no members, no guards); the accounts provider needs a whole auth module, which needs a users
/// module, which needs this adapter: it is built on the first call so the cycle never closes at
/// boot.
pub struct UsersAuth {
    deps: Deps,
    consents: Arc<ConsentProvider>,
    accounts: OnceLock<Arc<AccountsProvider>>,
}

impl UsersAuth {
    pub fn new(deps: &Deps) -> Self {
        Self {
            deps: deps.clone(),
            consents: oxb_mod_auth::consent_provider(deps, Arc::new(AuthAppConfig::new(deps))),
            accounts: OnceLock::new(),
        }
    }

    fn accounts(&self) -> &Arc<AccountsProvider> {
        self.accounts.get_or_init(|| {
            oxb_mod_auth::accounts_provider(
                &self.deps,
                oxb_mod_auth::Consumers {
                    members: Arc::new(AuthUsers::new(&self.deps)),
                    legal: Arc::new(AuthAppConfig::new(&self.deps)),
                    ban_list: Arc::new(NoSanctions),
                    appeals: Arc::new(NoSanctions),
                },
            )
        })
    }
}

#[async_trait]
impl ConsentCheck for UsersAuth {
    async fn has_current_consent(&self, user_id: &str) -> Result<bool, AppError> {
        self.consents.has(user_id).await
    }
}

#[async_trait]
impl Accounts for UsersAuth {
    async fn revoke_all_sessions(&self, user_id: &str) -> Result<(), AppError> {
        self.accounts().revoke_all_sessions(user_id).await
    }

    async fn redeem_restore_token(&self, token: &str) -> Result<Option<String>, AppError> {
        self.accounts().redeem_restore_token(token).await
    }

    async fn start_session(
        &self,
        user_id: &str,
        device: &DeviceInput,
        meta: &ClientMeta,
    ) -> Result<AuthPayload, AppError> {
        self.accounts().start_session(user_id, device, meta).await
    }

    async fn purge_member(&self, conn: Conn<'_>, user_id: &str) -> Result<(), AppError> {
        self.accounts().purge_member(conn, user_id).await
    }

    async fn verify_google(&self, id_token: &str) -> Result<VerifiedIdentity, AppError> {
        self.accounts().verify_google(id_token).await
    }

    async fn request_email_otp(
        &self,
        email: &str,
        locale: Locale,
        ip: &str,
    ) -> Result<OtpChallenge, AppError> {
        self.accounts().request_email_otp(email, locale, ip).await
    }

    async fn verify_email_otp(&self, challenge_id: &str, code: &str) -> Result<String, AppError> {
        self.accounts().verify_email_otp(challenge_id, code).await
    }

    async fn is_banned(&self, q: &BanListQuery) -> Result<bool, AppError> {
        self.accounts().is_banned(q).await
    }

    async fn identities(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Vec<UserIdentity>, AppError> {
        self.accounts().identities(conn, user_id).await
    }

    async fn consents(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<UserConsent>, AppError> {
        self.accounts().consents(conn, user_id).await
    }

    async fn user_ids_by_subject(
        &self,
        conn: Conn<'_>,
        subject: &str,
    ) -> Result<Vec<String>, AppError> {
        self.accounts().user_ids_by_subject(conn, subject).await
    }

    async fn active_sessions(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Vec<UserSession>, AppError> {
        self.accounts().active_sessions(conn, user_id).await
    }

    async fn identity_by_subject(
        &self,
        conn: Conn<'_>,
        provider: &str,
        subject: &str,
    ) -> Result<Option<UserIdentity>, AppError> {
        self.accounts()
            .identity_by_subject(conn, provider, subject)
            .await
    }

    async fn create_identity(
        &self,
        conn: Conn<'_>,
        identity: UserIdentity,
    ) -> Result<(), AppError> {
        self.accounts().create_identity(conn, identity).await
    }

    async fn lock_identities(&self, conn: Conn<'_>, user_id: &str) -> Result<(), AppError> {
        self.accounts().lock_identities(conn, user_id).await
    }

    async fn delete_identity(&self, conn: Conn<'_>, id: &str) -> Result<(), AppError> {
        self.accounts().delete_identity(conn, id).await
    }

    async fn set_email_identity(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        email: &str,
        now: DateTime<Utc>,
    ) -> Result<String, AppError> {
        self.accounts()
            .set_email_identity(conn, user_id, email, now)
            .await
    }

    async fn email_taken(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        email: &str,
    ) -> Result<bool, AppError> {
        self.accounts().email_taken(conn, user_id, email).await
    }
}
