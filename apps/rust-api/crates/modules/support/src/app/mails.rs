//! The mails of support requests: every method enqueues and returns, so a request never waits on
//! SMTP and a queue hiccup is logged rather than failing a saved request.

use std::collections::BTreeMap;

use oxb_infra_queue::{EnqueueOptions, QueueExt};
use serde_json::{Value, json};

use super::UseCases;
use crate::domain::Request;
use crate::domain::jobs::{MAIL, MailPayload};

fn locale(v: Option<&str>) -> &'static str {
    if v == Some("vi") { "vi" } else { "en" }
}

fn data(pairs: Vec<(&str, Value)>) -> BTreeMap<String, Value> {
    pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

impl UseCases {
    /// Queues the inbox copy for staff and the acknowledgement for the requester.
    pub(super) async fn mail_request_received(&self, r: &Request, requester_email: &str) {
        let opt = |v: &Option<String>| v.clone().unwrap_or_default();
        if self.inbox_email.is_empty() {
            tracing::warn!(
                "support: SUPPORT_INBOX_EMAIL is not set; request not mailed to the inbox"
            );
        } else {
            self.enqueue_mail(MailPayload {
                template: "support-request-received".to_owned(),
                to: self.inbox_email.clone(),
                data: data(vec![
                    ("audience", json!("inbox")),
                    ("category", json!(r.category.as_str())),
                    ("message", json!(r.message)),
                    ("appVersion", json!(opt(&r.app_version))),
                    ("platform", json!(opt(&r.platform))),
                    ("requestLocale", json!(opt(&r.locale))),
                    ("requesterEmail", json!(requester_email)),
                    ("adminUrl", json!(self.admin_url)),
                ]),
            })
            .await;
        }
        if !requester_email.is_empty() {
            self.enqueue_mail(MailPayload {
                template: "support-request-received".to_owned(),
                to: requester_email.to_owned(),
                data: data(vec![
                    ("audience", json!("member")),
                    ("category", json!(r.category.as_str())),
                    ("message", json!(r.message)),
                    ("locale", json!(locale(r.locale.as_deref()))),
                ]),
            })
            .await;
        }
    }

    /// Queues the admin's note to the requester in their language.
    pub(super) async fn mail_reply(&self, to: &str, note: &str, original: &str, loc: Option<&str>) {
        self.enqueue_mail(MailPayload {
            template: "support-request-reply".to_owned(),
            to: to.to_owned(),
            data: data(vec![
                ("note", json!(note)),
                ("originalMessage", json!(original)),
                ("locale", json!(locale(loc))),
            ]),
        })
        .await;
    }

    async fn enqueue_mail(&self, payload: MailPayload) {
        if let Err(e) = self
            .jobs
            .enqueue_json(MAIL, &payload, EnqueueOptions::new())
            .await
        {
            tracing::error!(template = %payload.template, error = %e, "support: could not queue mail");
        }
    }
}
