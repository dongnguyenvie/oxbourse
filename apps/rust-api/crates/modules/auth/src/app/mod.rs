//! The use cases of the auth module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared in `ports`, so a use
//! case never sees sqlx.

mod accept_consent;
mod accounts;
mod auth_methods;
mod change_password;
mod consents;
mod identity_tokens;
mod my_password;
mod my_sessions;
mod otp;
mod otp_mail_job;
mod password;
mod platform_reads;
mod ports;
mod publish_signed_out;
mod publish_signed_out_everywhere;
mod publish_signed_up;
mod refresh_session;
mod request_email_otp;
mod request_step_up_otp;
mod revoke_session;
mod session_issuer;
mod set_password;
mod sign_in;
mod sign_in_with_google;
mod sign_in_with_password;
mod sign_out;
mod sign_out_everywhere;
mod sign_up_with_password;
mod step_up;
#[cfg(test)]
#[path = "../../tests/harness/mod.rs"]
pub(crate) mod testing;
mod validator;
mod verify_email_otp;
mod verify_step_up_otp;
mod verify_step_up_password;

pub use accounts::AccountsProvider;
pub use auth_methods::AuthMethods;
pub use consents::ConsentGate;
pub use consents::ConsentProvider;
pub use identity_tokens::{IdentityVerifier, Idp, IdpError, IdpSettings, non_empty_ids};
pub use my_sessions::MemberSession;
pub use otp::{cooldown_at, cooldown_gate};
pub(crate) use otp_mail_job::otp_mail_options;
pub use platform_reads::PlatformReadsProvider;
pub use ports::{
    BanListChecker, Consumers, Legal, LegalVersions, Members, Repository, SanctionAppeals,
};
pub use sign_in::{SignInContext, VerifiedSignIn};
pub use step_up::{STEP_UP_TTL, StepUpGate, StepUpProvider, step_up_required};
pub use validator::MemberTokenValidator;

use std::sync::Arc;
use std::time::Duration;

use oxb_infra_cache::Cache;
use oxb_infra_events::Publisher;
use oxb_infra_mailer::TemplatedMailer;
use oxb_infra_observability::Analytics;
use oxb_infra_queue::Queue;
use oxb_infra_ratelimit::Limiter;
use oxb_infra_security::{PasswordHashing, TokenProvider};
use oxb_kernel_core::Clock;
use oxb_kernel_db::Db;
use oxb_kernel_http::{GuardState, Guards};

/// The session lifetimes and cap, the OTP secret and the sign-in methods, from `config`.
#[derive(Clone)]
pub struct Settings {
    pub access_ttl: Duration,
    pub refresh_ttl: Duration,
    pub max_sessions: u32,
    /// `AUTH_OTP_SECRET`: the HMAC key of OTP codes (ACC-5); empty refuses every code.
    pub otp_secret: String,
    /// `AUTH_PASSWORD_ENABLED`: email + password sign-up and sign-in (ACC-196).
    pub password_enabled: bool,
    /// `AUTH_EMAIL_CODE_ENABLED`: emailed codes for sign-in, step-up and email change (ACC-197).
    pub email_code_enabled: bool,
}

/// What `UseCases::new` takes.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub cache: Arc<dyn Cache>,
    pub events: Arc<dyn Publisher>,
    pub limiter: Arc<dyn Limiter>,
    pub tokens: Arc<dyn TokenProvider>,
    pub guards: Arc<Guards>,
    pub mail: Arc<TemplatedMailer>,
    /// Enqueues the code mails (`auth.otp-mail`).
    pub jobs: Arc<dyn Queue>,
    pub analytics: Arc<dyn Analytics>,
    /// Argon2id on the bounded pool (ENG-602): member passwords (ACC-198).
    pub hasher: Arc<dyn PasswordHashing>,
    pub settings: Settings,
    pub consents: Arc<ConsentProvider>,
    pub consumers: Consumers,
    /// The identity provider (Google, EXC-2).
    pub idp: Idp,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
    clock: Arc<dyn Clock>,
    cache: Arc<dyn Cache>,
    events: Arc<dyn Publisher>,
    limiter: Arc<dyn Limiter>,
    tokens: Arc<dyn TokenProvider>,
    guards: Arc<Guards>,
    mail: Arc<TemplatedMailer>,
    jobs: Arc<dyn Queue>,
    analytics: Arc<dyn Analytics>,
    hasher: Arc<dyn PasswordHashing>,
    /// The hash an unknown email is checked against, so both refusals cost the same (ACC-199).
    dummy_hash: std::sync::OnceLock<String>,
    settings: Settings,
    consents: Arc<ConsentProvider>,
    members: Arc<dyn Members>,
    ban_list: Arc<dyn BanListChecker>,
    appeals: Arc<dyn SanctionAppeals>,
    idp: Idp,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            repo: c.repo,
            db: c.db,
            clock: c.clock,
            cache: c.cache,
            events: c.events,
            limiter: c.limiter,
            tokens: c.tokens,
            guards: c.guards,
            mail: c.mail,
            jobs: c.jobs,
            analytics: c.analytics,
            hasher: c.hasher,
            dummy_hash: std::sync::OnceLock::new(),
            settings: c.settings,
            consents: c.consents,
            members: c.consumers.members,
            ban_list: c.consumers.ban_list,
            appeals: c.consumers.appeals,
            idp: c.idp,
        }
    }

    /// The consent guard of member operations.
    pub async fn require_consent(&self, user_id: &str) -> Result<(), oxb_kernel_core::AppError> {
        self.consents.require(user_id).await
    }
}

impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
