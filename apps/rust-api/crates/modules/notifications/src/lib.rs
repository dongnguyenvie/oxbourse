//! `oxb_mod_notifications`: device push tokens, the per-type push toggles, push delivery through
//! Expo with receipts, and the listeners that drop a member's tokens (notifications.md NTF-1..18).
//! Core is RB-5.3; marketing comes with RB-5.4 / RB-5.5.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `NotificationsModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_infra_events::{Delivery, listen};
use oxb_infra_queue::HandlerOptions;
use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};
use oxb_mod_auth_port::{SIGNED_OUT, SIGNED_OUT_EVERYWHERE, SignedOut, SignedOutEverywhere};
use oxb_mod_chats_port::{MESSAGE_SENT, MessageSent};
use oxb_mod_users_port::{DELETED, Deleted, PURGED, Purged};

pub use oxb_mod_users_port::notifications::{MailAudienceMember, MailAudienceQuery, MailMember};

pub use crate::app::{
    Accounts, Admins, Blocks, Chats, Consumers, MailMembers, Marketing, NotificationsProvider,
    PushAccount,
};
use crate::app::{Components, UseCases};
use crate::domain::constants::LANE;
use crate::domain::jobs::{
    CRON_PURGE_STALE, DISPATCH, DISPATCH_TIMEOUT, DispatchPayload, PURGE_STALE_TOKENS, PUSH,
    PUSH_ATTEMPTS, PUSH_BACKOFF, PushPayload, RECEIPTS, ReceiptsPayload, SCHEDULE_STALE_PURGE,
    SEND, SEND_ATTEMPTS, SendPayload,
};

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "notifications";

/// The value of an optional secret, empty when unset.
fn secret(s: &Option<oxb_kernel_config::Secret<String>>) -> String {
    s.as_ref().map(|s| s.expose().clone()).unwrap_or_default()
}

/// The notifications module, built once at boot by `oxb_app::modules::notifications`.
pub struct NotificationsModule {
    cases: Arc<UseCases>,
}

impl NotificationsModule {
    /// Wires the repository and the use cases on the shared components and the consumed providers.
    pub fn new(deps: &Deps, consumers: Consumers) -> Self {
        Self {
            cases: Arc::new(UseCases::new(Components {
                repo: Arc::new(infra::PgStore),
                consents: Arc::new(infra::PgStore),
                campaigns: Arc::new(infra::PgStore),
                deliveries: Arc::new(infra::PgStore),
                audit: deps.audit.clone(),
                mail: deps.mail.clone(),
                mailer: deps.mailer.clone(),
                limiter: deps.ratelimit.clone(),
                marketing: Marketing {
                    unsubscribe_secret: secret(&deps.config.mail.marketing_unsubscribe_secret),
                    webhook_secret: secret(&deps.config.mail.email_webhook_secret),
                    sns_topics: deps.config.mail.ses_sns_topic_arns.clone(),
                    from: deps.config.mail.marketing_from.clone(),
                    public_web_url: deps.config.http.public_web_url.clone(),
                    public_api_url: deps.config.http.public_api_url.clone(),
                },
                db: deps.db.clone(),
                clock: deps.clock.clone(),
                jobs: deps.jobs.clone(),
                cache: deps.cache.clone(),
                push: deps.push.clone(),
                guards: deps.guards.clone(),
                consumers,
            })),
        }
    }

    /// The push request API other modules consume through `oxb_mod_notifications_port`.
    pub fn provider(&self) -> Arc<NotificationsProvider> {
        Arc::new(NotificationsProvider::new(self.cases.clone()))
    }
}

impl Module for NotificationsModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn mail_templates(&self) -> &'static [&'static str] {
        &["marketing-campaign"]
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    fn jobs(&self, jobs: &mut JobRegistry, outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                PUSH,
                HandlerOptions::default()
                    .attempts(PUSH_ATTEMPTS)
                    .backoff(PUSH_BACKOFF),
                move |payload: PushPayload, _job| {
                    let cases = cases.clone();
                    async move { cases.run_push(payload).await }
                },
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                RECEIPTS,
                HandlerOptions::default(),
                move |payload: ReceiptsPayload, _job| {
                    let cases = cases.clone();
                    async move { cases.run_receipts(payload).await }
                },
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                PURGE_STALE_TOKENS,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_purge_stale_tokens().await }
                },
            )?;
            jobs.schedule(
                SCHEDULE_STALE_PURGE,
                CRON_PURGE_STALE,
                PURGE_STALE_TOKENS,
                &serde_json::Value::Null,
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                DISPATCH,
                HandlerOptions::default().timeout(DISPATCH_TIMEOUT),
                move |payload: DispatchPayload, _job| {
                    let cases = cases.clone();
                    async move { cases.run_dispatch_campaign(payload).await }
                },
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                SEND,
                HandlerOptions::default().attempts(SEND_ATTEMPTS),
                move |payload: SendPayload, job| {
                    let cases = cases.clone();
                    async move { cases.run_send_campaign(payload, &job).await }
                },
            )?;
        }
        {
            let cases = self.cases.clone();
            listen(
                jobs,
                outbox,
                LANE,
                MESSAGE_SENT,
                move |event: MessageSent, _delivery| {
                    let cases = cases.clone();
                    async move { cases.on_message_sent(event).await }
                },
            )?;
        }
        // gen:jobs

        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            LANE,
            SIGNED_OUT,
            move |e: SignedOut, _: Delivery| {
                let cases = cases.clone();
                async move { cases.on_signed_out(&e.user_id, &e.device_id).await }
            },
        )?;
        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            LANE,
            SIGNED_OUT_EVERYWHERE,
            move |e: SignedOutEverywhere, _: Delivery| {
                let cases = cases.clone();
                async move { cases.on_user_gone(&e.user_id).await }
            },
        )?;
        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            LANE,
            DELETED,
            move |e: Deleted, _: Delivery| {
                let cases = cases.clone();
                async move { cases.on_user_gone(&e.user_id).await }
            },
        )?;
        let cases = self.cases.clone();
        listen(jobs, outbox, LANE, PURGED, move |e: Purged, _: Delivery| {
            let cases = cases.clone();
            async move { cases.on_user_purged(&e.user_id).await }
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use oxb_kernel_platform::{EventRouter, JobRegistry, Module};

    use super::NotificationsModule;
    use crate::app::testing::Harness;

    #[derive(Default)]
    struct Routes(Mutex<Vec<(String, String)>>);

    impl EventRouter for Routes {
        fn route(&self, lane: &str, topic: &str) {
            self.0.lock().unwrap().push((lane.into(), topic.into()));
        }
    }

    #[tokio::test]
    async fn router_operations() {
        let h = Harness::offline();
        let module = NotificationsModule {
            cases: h.cases.clone(),
        };
        assert_eq!(module.name(), "notifications");
        let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
            .nest("/v1", module.router())
            .split_for_parts();
        let v = serde_json::to_value(&doc).unwrap();
        let mut ops = Vec::new();
        for (path, item) in v["paths"].as_object().unwrap() {
            for (method, op) in item.as_object().unwrap() {
                ops.push((
                    method.clone(),
                    path.clone(),
                    op["operationId"].as_str().unwrap().to_owned(),
                    op["tags"].to_string(),
                ));
            }
        }
        ops.sort();
        let got: Vec<(&str, &str, &str, &str)> = ops
            .iter()
            .map(|(m, p, o, t)| (m.as_str(), p.as_str(), o.as_str(), t.as_str()))
            .collect();
        let user = r#"["notifications"]"#;
        let admin = r#"["admin-notifications"]"#;
        let mut want = vec![
            ("delete", "/v1/push-tokens", "unregisterPushToken", user),
            ("post", "/v1/push-tokens", "registerPushToken", user),
            (
                "get",
                "/v1/notification-preferences",
                "notificationPreferences",
                user,
            ),
            (
                "patch",
                "/v1/notification-preferences",
                "updateNotificationPreferences",
                user,
            ),
            (
                "get",
                "/v1/marketing-email-consent",
                "marketingEmailConsent",
                user,
            ),
            (
                "put",
                "/v1/marketing-email-consent",
                "setMarketingEmailOptIn",
                user,
            ),
            (
                "post",
                "/v1/marketing-email-unsubscriptions",
                "unsubscribeMarketingEmail",
                user,
            ),
            (
                "get",
                "/v1/admin/campaign-audiences",
                "adminCampaignAudience",
                admin,
            ),
            ("get", "/v1/admin/campaigns", "adminCampaigns", admin),
            ("post", "/v1/admin/campaigns", "adminCreateCampaign", admin),
            ("get", "/v1/admin/campaigns/{id}", "adminCampaign", admin),
            (
                "put",
                "/v1/admin/campaigns/{id}",
                "adminUpdateCampaign",
                admin,
            ),
            (
                "get",
                "/v1/admin/campaigns/{id}/preview",
                "adminCampaignPreview",
                admin,
            ),
            (
                "post",
                "/v1/admin/campaigns/{id}/cancel",
                "adminCancelCampaign",
                admin,
            ),
            (
                "post",
                "/v1/admin/campaigns/{id}/schedule",
                "adminScheduleCampaign",
                admin,
            ),
            (
                "post",
                "/v1/admin/campaigns/{id}/test-send",
                "adminTestSendCampaign",
                admin,
            ),
        ];
        want.sort();
        assert_eq!(got, want);

        // the jobs: push, receipts, the purge, the dispatch and the send, and one job per event
        let routes = Routes::default();
        let mut jobs = JobRegistry::new();
        module.jobs(&mut jobs, &routes).unwrap();
        jobs.check().unwrap();
        let names: Vec<_> = jobs.names().collect();
        assert_eq!(
            names,
            [
                "marketing.dispatch",
                "marketing.send",
                "notifications.on-auth-signed-out",
                "notifications.on-auth-signed-out-everywhere",
                "notifications.on-chats-message-sent",
                "notifications.on-users-deleted",
                "notifications.on-users-purged",
                "notifications.purge-stale-tokens",
                "notifications.push",
                "notifications.receipts",
            ]
        );
        let mut topics: Vec<_> = routes
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(lane, t)| format!("{lane}/{t}"))
            .collect();
        topics.sort();
        assert_eq!(
            topics,
            [
                "notifications/auth.signedOut",
                "notifications/auth.signedOutEverywhere",
                "notifications/chats.messageSent",
                "notifications/users.deleted",
                "notifications/users.purged",
            ]
        );
    }
}
