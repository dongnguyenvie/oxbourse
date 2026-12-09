//! The use cases of the notifications module, one per file. [`UseCases`] holds what they share and
//! each use case is one method in its own file; the traits they need are declared in [`ports`], so
//! a use case never sees sqlx.

pub mod audience;
mod audience_size;
pub mod campaign;
mod campaign_finish;
pub mod campaign_props;
mod cancel_campaign;
mod check_receipts;
mod create_campaign;
mod deliver_push;
mod dispatch_campaign;
mod get_campaign;
pub mod get_consent;
mod list_campaigns;
mod listeners;
mod notification_preferences;
pub mod ports;
mod preview_campaign;
mod provider;
mod provider_event;
mod purge_stale_tokens;
mod push_gate;
mod register_push_token;
mod schedule_campaign;
mod send_campaign;
pub mod set_consent;
mod sns_events;
mod test_send_campaign;
mod unregister_push_token;
pub mod unsubscribe;
mod update_campaign;
mod update_notification_preferences;
mod verify_sns;

#[cfg(test)]
#[path = "../../tests/harness/mod.rs"]
pub(crate) mod testing;

use std::sync::Arc;

use oxb_infra_audit::AuditWriter;
use oxb_infra_cache::Cache;
use oxb_infra_mailer::{Mailer, TemplatedMailer};
use oxb_infra_push::Sender;
use oxb_infra_queue::{JobError, Queue};
use oxb_infra_ratelimit::Limiter;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::Db;
use oxb_kernel_http::{GuardState, Guards};

pub use campaign::{AdminMeta, CampaignRepository, DeliveryRepository, Transition};
pub use get_consent::{Consent, ConsentEvent, ConsentRepository, ConsentState, Suppression};
pub use ports::{
    Accounts, Admins, Blocks, Chats, Consumers, MailMembers, PushAccount, Repository, TokenWrite,
};
pub use preview_campaign::CampaignPreview;
pub use provider::NotificationsProvider;
pub use provider_event::{ProviderEvent, email_hash};
pub use register_push_token::RegisterPushTokenInput;
pub use set_consent::Meta;
pub use sns_events::{SnsEnvelope, sns_events};
pub use unsubscribe::{
    TOKEN_MAX, invalid_unsubscribe_token, sign_unsubscribe_token, verify_unsubscribe_token,
};
pub use verify_sns::VerifySns;

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    consents: Arc<dyn ConsentRepository>,
    campaigns: Arc<dyn CampaignRepository>,
    deliveries: Arc<dyn DeliveryRepository>,
    audit: Arc<dyn AuditWriter>,
    mail: Arc<TemplatedMailer>,
    mailer: Arc<dyn Mailer>,
    limiter: Arc<dyn Limiter>,
    marketing: Marketing,
    sns: VerifySns,
    db: Db,
    clock: Arc<dyn Clock>,
    jobs: Arc<dyn Queue>,
    cache: Arc<dyn Cache>,
    push: Arc<dyn Sender>,
    guards: Arc<Guards>,
    consumers: Consumers,
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    pub consents: Arc<dyn ConsentRepository>,
    pub campaigns: Arc<dyn CampaignRepository>,
    pub deliveries: Arc<dyn DeliveryRepository>,
    pub audit: Arc<dyn AuditWriter>,
    pub mail: Arc<TemplatedMailer>,
    pub mailer: Arc<dyn Mailer>,
    pub limiter: Arc<dyn Limiter>,
    pub marketing: Marketing,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub jobs: Arc<dyn Queue>,
    pub cache: Arc<dyn Cache>,
    pub push: Arc<dyn Sender>,
    pub guards: Arc<Guards>,
    pub consumers: Consumers,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            sns: VerifySns::new(&c.marketing.sns_topics),
            repo: c.repo,
            consents: c.consents,
            campaigns: c.campaigns,
            deliveries: c.deliveries,
            audit: c.audit,
            mail: c.mail,
            mailer: c.mailer,
            limiter: c.limiter,
            marketing: c.marketing,
            db: c.db,
            clock: c.clock,
            jobs: c.jobs,
            cache: c.cache,
            push: c.push,
            guards: c.guards,
            consumers: c.consumers,
        }
    }
}

/// The marketing secrets and the SES topics (`MARKETING_UNSUBSCRIBE_SECRET`,
/// `EMAIL_WEBHOOK_SECRET`, `SES_SNS_TOPIC_ARNS`).
#[derive(Debug, Clone, Default)]
pub struct Marketing {
    pub unsubscribe_secret: String,
    pub webhook_secret: String,
    pub sns_topics: Vec<String>,
    pub from: String,
    pub public_web_url: String,
    pub public_api_url: String,
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}

/// A failure the queue retries.
pub fn retry(e: impl Into<AppError>) -> JobError {
    JobError::retry(e.into().to_string())
}
