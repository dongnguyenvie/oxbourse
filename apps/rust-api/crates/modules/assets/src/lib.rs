//! `oxb_mod_assets`: the asset registry (WAL-2..4, WAL-6): the public reads `listAssets` and
//! `getAsset`, the staff operations `admin*` (XAD-12), the registry cache dropped by `assets.changed`, and the [`AssetsReader`] other
//! modules consume through `oxb_mod_assets_port`.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `AssetsModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_infra_events::{Delivery, listen};
use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};
use oxb_mod_assets_port::{CHANGED, Changed};

pub use crate::app::AssetsReader;
use crate::app::{Audit, UseCases};
use crate::domain::LANE;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "assets";

/// The assets module, built once at boot by `oxb_app::modules::assets`.
pub struct AssetsModule {
    cases: Arc<UseCases>,
}

impl AssetsModule {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps, audit: Arc<dyn Audit>) -> Self {
        Self {
            cases: Arc::new(UseCases::new(
                Arc::new(infra::PgStore),
                deps.db.clone(),
                deps.cache.clone(),
                deps.clock.clone(),
                deps.events.clone(),
                audit,
                deps.guards.clone(),
            )),
        }
    }

    /// The reader other modules consume through the port crate.
    pub fn reader(&self) -> Arc<AssetsReader> {
        Arc::new(AssetsReader::new(self.cases.clone()))
    }
}

impl Module for AssetsModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    /// The listener that drops the cached registry (WAL-4); the event runs once per deployment
    /// (ENG-474) and the cache TTL bounds a missed one.
    fn jobs(&self, jobs: &mut JobRegistry, outbox: &dyn EventRouter) -> Result<(), QueueError> {
        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            LANE,
            CHANGED,
            move |_: Changed, _: Delivery| {
                let cases = cases.clone();
                async move { cases.on_changed().await }
            },
        )?;
        // gen:jobs
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use async_trait::async_trait;
    use oxb_infra_cache::memory::MemoryCache;
    use oxb_kernel_core::FixedClock;
    use oxb_kernel_db::{Conn, Db, DbError, DbOptions};

    use crate::app::{Audit, Repository, UseCases};
    use crate::domain::{Asset, AssetChanges, NetworkChanges, NewAsset, NewNetwork};

    struct Fake {
        reads: AtomicUsize,
    }

    #[async_trait]
    impl Repository for Fake {
        async fn list_assets(&self, _conn: Conn<'_>) -> Result<Vec<Asset>, DbError> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            let asset = |code: &str, enabled| Asset {
                id: code.into(),
                code: code.into(),
                name: code.into(),
                scale: 6,
                enabled,
                withdraw_daily_limit: None,
                withdraw_review_threshold: None,
                withdraw_dual_threshold: None,
                networks: vec![],
            };
            Ok(vec![asset("ETH", true), asset("OLD", false)])
        }

        async fn find_asset(&self, _: Conn<'_>, _: &str) -> Result<Option<Asset>, DbError> {
            Ok(None)
        }

        async fn insert_asset(&self, _: Conn<'_>, _: &str, _: &NewAsset) -> Result<(), DbError> {
            Ok(())
        }

        async fn update_asset(
            &self,
            _: Conn<'_>,
            _: &str,
            _: &AssetChanges,
        ) -> Result<bool, DbError> {
            Ok(false)
        }

        async fn insert_network(
            &self,
            _: Conn<'_>,
            _: &str,
            _: &str,
            _: &NewNetwork,
        ) -> Result<bool, DbError> {
            Ok(false)
        }

        async fn update_network(
            &self,
            _: Conn<'_>,
            _: &str,
            _: &str,
            _: &NetworkChanges,
        ) -> Result<bool, DbError> {
            Ok(false)
        }
    }

    struct NoAudit;

    #[async_trait]
    impl Audit for NoAudit {
        async fn record(
            &self,
            _: &mut oxb_kernel_db::Tx<'_>,
            _: oxb_mod_admin_port::StaffAction,
        ) -> Result<(), oxb_kernel_core::AppError> {
            Ok(())
        }
    }

    struct NoEvents;

    impl oxb_infra_events::Publisher for NoEvents {
        fn publish<'a, 'c>(
            &'a self,
            _tx: &'a mut oxb_kernel_db::Tx<'c>,
            _topic: &'a str,
            _payload: serde_json::Value,
        ) -> oxb_infra_queue::BoxFuture<'a, Result<(), oxb_infra_events::EventsError>> {
            Box::pin(std::future::ready(Ok(())))
        }
    }

    fn cases(repo: Arc<Fake>) -> UseCases {
        UseCases::new(
            repo,
            Db::connect_lazy(&DbOptions::new("postgres://u:p@127.0.0.1:1/none")).unwrap(),
            Arc::new(MemoryCache::new(10)),
            Arc::new(FixedClock::new(std::time::SystemTime::now().into())),
            Arc::new(NoEvents),
            Arc::new(NoAudit),
            Arc::new(oxb_kernel_http::Guards::new()),
        )
    }

    #[tokio::test]
    async fn reads_are_cached_until_assets_changed() {
        let repo = Arc::new(Fake {
            reads: AtomicUsize::new(0),
        });
        let c = cases(repo.clone());
        let listed = c.list_assets().await.unwrap();
        assert_eq!(listed.assets.len(), 1, "disabled assets are not listed");
        c.get_asset("ETH").await.unwrap();
        assert_eq!(repo.reads.load(Ordering::SeqCst), 1, "second read is a hit");
        assert!(c.get_asset("OLD").await.is_err(), "disabled is not found");
        assert!(c.get_asset("nope").await.is_err());
        c.on_changed().await.unwrap();
        c.list_assets().await.unwrap();
        assert_eq!(
            repo.reads.load(Ordering::SeqCst),
            2,
            "event dropped the cache"
        );
    }
}
