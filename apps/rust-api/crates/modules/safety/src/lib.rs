//! `oxb_mod_safety`: blocks, reports with evidence, flags and the auto-hide (safety.md SAF-1..40).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! Built in RB-7.2.
//!
//! `SafetyModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_infra_events::{Delivery, listen};
use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};
use oxb_mod_users_port::{PURGED, Purged};

pub use crate::app::{
    ChatMessage, Consumers, Conversations, Export, ExportBlock, ExportReport, Members,
    ModerationRepository, Objects, ProfileText, SafetyProvider, Snapshots, SourcePhoto,
};
use crate::app::{Components, UseCases};
use crate::domain::constants::LANE;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "safety";

/// The cross-module surface of safety, built from `Deps` alone: the adapters of users and
/// notifications use it without waiting for the consumers safety itself needs (ENG-583).
pub fn provider(deps: &Deps) -> SafetyProvider {
    SafetyProvider::new(
        Arc::new(infra::PgStore),
        Arc::new(infra::PgStore),
        deps.db.clone(),
        deps.clock.clone(),
        deps.events.clone(),
    )
}

/// The safety module, built once at boot by `oxb_app::modules::safety`.
pub struct SafetyModule {
    cases: Arc<UseCases>,
}

impl SafetyModule {
    /// Wires the use cases on the shared components and the consumed providers.
    pub fn new(deps: &Deps, consumers: Consumers) -> Self {
        Self {
            cases: Arc::new(UseCases::new(Components {
                core: provider(deps),
                db: deps.db.clone(),
                clock: deps.clock.clone(),
                events: deps.events.clone(),
                limiter: deps.ratelimit.clone(),
                guards: deps.guards.clone(),
                consumers,
            })),
        }
    }
}

impl Module for SafetyModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    fn jobs(&self, jobs: &mut JobRegistry, outbox: &dyn EventRouter) -> Result<(), QueueError> {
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
    use oxb_infra_events::MemoryOutbox;
    use oxb_kernel_platform::Module;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn router_operations() {
        let h = Harness::new();
        let module = crate::SafetyModule {
            cases: h.cases.clone(),
        };
        assert_eq!(module.name(), "safety");
        let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
            .nest("/v1", module.router())
            .split_for_parts();
        let v = serde_json::to_value(&doc).unwrap();
        let mut ops = Vec::new();
        for (path, item) in v["paths"].as_object().unwrap() {
            for (method, op) in item.as_object().unwrap() {
                assert_eq!(op["tags"], serde_json::json!(["safety"]), "{path}");
                ops.push((
                    method.clone(),
                    path.clone(),
                    op["operationId"].as_str().unwrap().to_owned(),
                ));
            }
        }
        ops.sort();
        let want = |m: &str, p: &str, o: &str| (m.to_owned(), p.to_owned(), o.to_owned());
        assert_eq!(
            ops,
            vec![
                want("post", "/v1/safety/blocks", "blockUser"),
                want("post", "/v1/safety/reports", "reportUser"),
            ]
        );

        // jobs(): the users.purged listener on lane safety
        let out = MemoryOutbox::new(None);
        let mut reg = oxb_kernel_platform::JobRegistry::new();
        module.jobs(&mut reg, &out).unwrap();
        assert_eq!(
            reg.names().collect::<Vec<_>>(),
            [oxb_infra_events::job_name("safety", oxb_mod_users_port::PURGED).as_str()]
        );
        assert_eq!(out.routes().lanes(oxb_mod_users_port::PURGED), ["safety"]);
        assert!(reg.check().is_ok());
    }
}
