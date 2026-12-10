//! `oxb_mod_files`: presigned uploads, their confirmation, orphan cleanup and the files provider
//! other modules consume (ENG-606).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `FilesModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

// the test harness (`tests/harness`) names the crate as the integration tests do
#[cfg(test)]
extern crate self as oxb_mod_files;

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

pub use app::FilesProvider;
/// The port DTO `oxb_app` adapts `FilesProvider` with (ENG-581: `oxb_app` reaches ports through the module).
pub use oxb_mod_files_port::PresignRequest;

use std::sync::Arc;

use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};

use crate::app::{Components, UseCases};
use crate::domain::jobs::CLEANUP_ORPHANS;
use oxb_infra_queue::HandlerOptions;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "files";

/// The files module, built once at boot by `oxb_app::modules::files`.
pub struct FilesModule {
    cases: Arc<UseCases>,
}

impl FilesModule {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps) -> Self {
        Self {
            cases: Arc::new(UseCases::new(Components {
                repo: Arc::new(infra::PgFiles),
                db: deps.db.clone(),
                clock: deps.clock.clone(),
                storage: deps.storage.clone(),
                guards: deps.guards.clone(),
                public_url: deps.config.storage.public_url.clone().unwrap_or_default(),
                key_prefix: deps.config.storage.key_prefix.clone(),
                presign_ttl: deps.config.storage.presign_ttl,
                limiter: deps.ratelimit.clone(),
            })),
        }
    }

    /// The provider support and the users export consume (RB-5.2).
    pub fn provider(&self) -> Arc<FilesProvider> {
        Arc::new(FilesProvider::new(self.cases.clone()))
    }
}

impl Module for FilesModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    fn jobs(&self, jobs: &mut JobRegistry, _outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                CLEANUP_ORPHANS,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_cleanup_orphans().await }
                },
            )?;
            jobs.schedule(
                "files.cleanup-orphans-schedule",
                "0 * * * *",
                CLEANUP_ORPHANS,
                &serde_json::json!({}),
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
        let h = crate::app::testing::Harness::offline();
        let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
            .nest("/v1", crate::http::router(h.cases.clone()))
            .split_for_parts();
        let v = serde_json::to_value(&doc).unwrap();
        let mut ops = Vec::new();
        for (path, item) in v["paths"].as_object().unwrap() {
            for (method, op) in item.as_object().unwrap() {
                let tag = if path.starts_with("/v1/admin/") {
                    "admin-files"
                } else {
                    "files"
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
            ("post", "/v1/admin/files/{id}/confirm", "adminConfirmUpload"),
            ("post", "/v1/files/uploads", "createPresignedUpload"),
            ("post", "/v1/files/{id}/confirm", "confirmFileUpload"),
        ]
        .iter()
        .map(|(m, p, o)| (m.to_string(), p.to_string(), o.to_string()))
        .collect();
        expected.sort();
        assert_eq!(ops, expected);
    }
}
