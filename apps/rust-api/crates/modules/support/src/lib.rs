//! `oxb_mod_support`: member support and feedback requests, private screenshots, the staff queue and
//! the support mails (APP-15..20b).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `SupportModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

/// The port types of the traits in [`app`], re-exported so the adapters in `oxb_app` name them (ENG-581).
pub use oxb_mod_files_port::{FileRef, PresignRequest, UploadRef};
pub use oxb_mod_users_port::support::SupportMember;

// the test harness (`tests/harness`) names the crate as the integration tests do
#[cfg(test)]
extern crate self as oxb_mod_support;

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};

use crate::app::{Components, Files, Members, Staff, UseCases};
use crate::domain::jobs::{MAIL, MailPayload};
use oxb_infra_queue::HandlerOptions;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "support";

/// What the module consumes of other modules, adapted by `oxb_app` (ENG-583).
pub struct Providers {
    pub files: Arc<dyn Files>,
    pub members: Arc<dyn Members>,
    pub staff: Arc<dyn Staff>,
}

/// The support module, built once at boot by `oxb_app::modules::support`.
pub struct SupportModule {
    cases: Arc<UseCases>,
}

impl SupportModule {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps, providers: Providers) -> Self {
        Self {
            cases: Arc::new(UseCases::new(Components {
                repo: Arc::new(infra::PgSupport),
                db: deps.db.clone(),
                clock: deps.clock.clone(),
                jobs: deps.jobs.clone(),
                files: providers.files,
                members: providers.members,
                staff: providers.staff,
                audit: deps.audit.clone(),
                mail: deps.mail.clone(),
                limiter: deps.ratelimit.clone(),
                guards: deps.guards.clone(),
                inbox_email: deps
                    .config
                    .app
                    .support_inbox_email
                    .clone()
                    .unwrap_or_default(),
                admin_url: format!(
                    "{}/admin/support",
                    deps.config.http.public_web_url.trim_end_matches('/')
                ),
            })),
        }
    }
}

impl Module for SupportModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn mail_templates(&self) -> &'static [&'static str] {
        &["support-request-received", "support-request-reply"]
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    fn jobs(&self, jobs: &mut JobRegistry, _outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                MAIL,
                HandlerOptions::default(),
                move |payload: MailPayload, _job| {
                    let cases = cases.clone();
                    async move { cases.run_mail(payload).await }
                },
            )?;
        }
        // gen:jobs
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn router_operations() {
        let h = crate::app::testing::Harness::new();
        let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
            .nest("/v1", crate::http::router(h.cases.clone()))
            .split_for_parts();
        let v = serde_json::to_value(&doc).unwrap();
        let mut ops = Vec::new();
        for (path, item) in v["paths"].as_object().unwrap() {
            for (method, op) in item.as_object().unwrap() {
                let tag = if path.starts_with("/v1/admin/") {
                    "admin-support"
                } else {
                    "support"
                };
                assert_eq!(op["tags"], serde_json::json!([tag]), "{path}");
                ops.push((
                    method.clone(),
                    path.clone(),
                    op["operationId"].as_str().unwrap().to_owned(),
                ));
            }
        }
        ops.sort();
        let mut expected: Vec<(String, String, String)> = [
            ("get", "/v1/admin/support-requests", "adminSupportRequests"),
            (
                "get",
                "/v1/admin/support-requests/{id}",
                "adminSupportRequest",
            ),
            (
                "post",
                "/v1/admin/support-requests/{id}/close",
                "adminCloseSupportRequest",
            ),
            ("post", "/v1/support-requests", "submitSupportRequest"),
            (
                "post",
                "/v1/support-requests/screenshots",
                "createSupportScreenshotUpload",
            ),
            (
                "post",
                "/v1/support-requests/screenshots/{id}/confirm",
                "confirmSupportScreenshotUpload",
            ),
        ]
        .iter()
        .map(|(m, p, o)| (m.to_string(), p.to_string(), o.to_string()))
        .collect();
        expected.sort();
        assert_eq!(ops, expected);
    }
}
