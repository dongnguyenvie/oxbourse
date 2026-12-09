//! `oxb_mod_subscriptions` (SUB-1..42): store purchases (App Store, Google Play) verified through
//! `oxb_infra_storeverify`, the store notifications, the entitlements they grant, the expiry sweep
//! and the reconciliation. Real money goes through the stores (P7): no payment-processor code.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), the webhooks, the router.
//!
//! `SubscriptionsModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_infra_events::{Delivery, listen};
use oxb_infra_queue::HandlerOptions;
use oxb_infra_storeverify::Stores;
use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};
use oxb_mod_users_port::{PURGED, Purged};

pub use crate::app::{Consumers, MetricRow, SubscriptionsProvider};
use crate::app::{Entitlements, UseCases};
use crate::domain::constants::LANE;
use crate::domain::jobs::{
    CRON_EXPIRY_SWEEP, CRON_RECONCILE, EXPIRY_SWEEP, RECONCILE, SCHEDULE_EXPIRY_SWEEP,
    SCHEDULE_RECONCILE,
};

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "subscriptions";

fn entitlements(deps: &Deps) -> Arc<Entitlements> {
    Arc::new(Entitlements::new(
        Arc::new(infra::PgStore),
        deps.clock.clone(),
        deps.cache.clone(),
        deps.events.clone(),
        deps.analytics.clone(),
    ))
}

/// The read side other modules consume (ENG-583): plan, paid members, export, admin section and
/// metrics.
pub fn provider(deps: &Deps) -> SubscriptionsProvider {
    SubscriptionsProvider::new(
        deps.db.clone(),
        deps.clock.clone(),
        Arc::new(infra::PgStore),
        entitlements(deps),
    )
}

/// The subscriptions module, built once at boot by `oxb_app::modules::subscriptions`.
pub struct SubscriptionsModule {
    cases: Arc<UseCases>,
}

impl SubscriptionsModule {
    /// Wires the use cases on the shared components, the store drivers and the providers it
    /// consumes.
    pub fn new(deps: &Deps, stores: Stores, consumers: Consumers) -> Self {
        Self {
            cases: Arc::new(UseCases::new(
                deps.db.clone(),
                deps.clock.clone(),
                Arc::new(infra::PgStore),
                stores,
                entitlements(deps),
                consumers,
                deps.guards.clone(),
            )),
        }
    }
}

impl Module for SubscriptionsModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    fn jobs(&self, jobs: &mut JobRegistry, outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                EXPIRY_SWEEP,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_expiry_sweep().await }
                },
            )?;
            jobs.schedule(
                SCHEDULE_EXPIRY_SWEEP,
                CRON_EXPIRY_SWEEP,
                EXPIRY_SWEEP,
                &serde_json::json!({}),
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                RECONCILE,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_reconcile().await }
                },
            )?;
            jobs.schedule(
                SCHEDULE_RECONCILE,
                CRON_RECONCILE,
                RECONCILE,
                &serde_json::json!({}),
            )?;
        }
        let cases = self.cases.clone();
        listen(jobs, outbox, LANE, PURGED, move |e: Purged, _: Delivery| {
            let cases = cases.clone();
            async move { cases.on_user_purged(&e.user_id).await }
        })?;
        // gen:jobs
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use oxb_kernel_platform::{EventRouter, JobRegistry, Module};

    use super::SubscriptionsModule;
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
        let h = Harness::new();
        let module = SubscriptionsModule {
            cases: h.cases.clone(),
        };
        assert_eq!(module.name(), "subscriptions");
        let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
            .nest("/v1", module.router())
            .split_for_parts();
        let v = serde_json::to_value(&doc).unwrap();
        let mut ops = Vec::new();
        for (path, item) in v["paths"].as_object().unwrap() {
            for (method, op) in item.as_object().unwrap() {
                assert_eq!(op["tags"], serde_json::json!(["subscriptions"]), "{path}");
                ops.push((
                    method.clone(),
                    path.clone(),
                    op["operationId"].as_str().unwrap().to_owned(),
                ));
            }
        }
        ops.sort();
        let mut expected: Vec<(String, String, String)> = [
            (
                "post",
                "/v1/subscriptions/app-store/purchases",
                "verifyAppStorePurchase",
            ),
            (
                "post",
                "/v1/subscriptions/play/purchases",
                "verifyPlayPurchase",
            ),
            ("get", "/v1/subscriptions/me", "mySubscription"),
            ("get", "/v1/subscriptions/products", "subscriptionProducts"),
            ("post", "/v1/subscriptions/restore", "restorePurchases"),
        ]
        .iter()
        .map(|(m, p, o)| (m.to_string(), p.to_string(), o.to_string()))
        .collect();
        expected.sort();
        assert_eq!(ops, expected);
        // The two webhooks are plain routes, not in the contract.
        assert!(
            !v["paths"]
                .as_object()
                .unwrap()
                .keys()
                .any(|p| p.contains("webhooks"))
        );
        let (status, _) = crate::http::testcall::on(
            &h,
            "POST",
            "/v1/webhooks/app-store",
            None,
            Some(serde_json::json!({})),
        )
        .await;
        assert_eq!(status, 401);
    }

    #[tokio::test]
    async fn jobs_registered() {
        let h = Harness::new();
        let module = SubscriptionsModule {
            cases: h.cases.clone(),
        };
        let routes = Routes::default();
        let mut jobs = JobRegistry::new();
        module.jobs(&mut jobs, &routes).unwrap();
        let shown = format!("{jobs:?}");
        let names: Vec<_> = jobs.names().map(str::to_owned).collect();
        assert!(
            names.contains(&crate::domain::jobs::EXPIRY_SWEEP.to_string()),
            "{names:?}"
        );
        assert!(
            names.contains(&crate::domain::jobs::RECONCILE.to_string()),
            "{names:?}"
        );
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(
            shown.contains(crate::domain::jobs::SCHEDULE_EXPIRY_SWEEP),
            "{shown}"
        );
        assert!(
            shown.contains(crate::domain::jobs::SCHEDULE_RECONCILE),
            "{shown}"
        );
        assert_eq!(
            *routes.0.lock().unwrap(),
            [("subscriptions".to_string(), "users.purged".to_string())]
        );
        assert!(jobs.check().is_ok());
    }
}
