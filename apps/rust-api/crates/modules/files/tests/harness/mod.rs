//! The `UseCases` harness of the unit tests (RB-5.12): the real `PgFiles` over `TEST_DATABASE_URL`
//! (the use cases run on the pool), the in-memory object store and a clock the test moves. Every
//! test returns when the variable is unset. The clock starts in 2020 so a cleanup run in a test
//! only ever sees the rows that test made (other suites share the database).
#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use chrono::{TimeZone, Utc};
use oxb_kernel_core::Clock;
use oxb_kernel_db::Db;
use oxb_kernel_http::Guards;
use oxb_kernel_testkit::{FixedClock, MemoryStore, db};

use oxb_mod_files::app::*;
use oxb_mod_files::infra::PgFiles;

/// The use cases and the fakes a test reads back.
pub struct Harness {
    pub cases: Arc<UseCases>,
    pub db: Db,
    pub clock: Arc<FixedClock>,
    pub storage: Arc<MemoryStore>,
    pub repo: Arc<PgFiles>,
}

impl Harness {
    /// None when `TEST_DATABASE_URL` is unset.
    pub fn with_db() -> Option<Self> {
        Some(Self::build(db()?))
    }

    /// No database is reachable: only the paths that never touch it run.
    pub fn offline() -> Self {
        let url = "postgres://u:p@127.0.0.1:1/none";
        let db = Db::connect_lazy(&oxb_kernel_db::DbOptions::new(url)).unwrap();
        Self::build(db)
    }

    fn build(db: Db) -> Self {
        let clock = Arc::new(FixedClock::new(
            Utc.with_ymd_and_hms(2020, 1, 1, 12, 0, 0).unwrap(),
        ));
        let storage = Arc::new(MemoryStore::new());
        let repo = Arc::new(PgFiles);
        let cases = Arc::new(UseCases::new(Components {
            repo: repo.clone(),
            db: db.clone(),
            clock: clock.clone(),
            storage: storage.clone(),
            guards: Arc::new(Guards::new()),
            public_url: "https://cdn.test".into(),
            key_prefix: String::new(),
            presign_ttl: Duration::from_secs(600),
            limiter: Arc::new(oxb_infra_ratelimit::FixedWindow::new(
                Arc::new(oxb_infra_cache::memory::MemoryCache::new(1000)),
                "rl:",
            )),
        }));
        Self {
            cases,
            db,
            clock,
            storage,
            repo,
        }
    }

    /// A member row to own files.
    pub async fn owner(&self) -> String {
        oxb_kernel_testkit::seed_user(&self.db, &oxb_kernel_testkit::email("files")).await
    }

    /// `UPLOADED` to `ATTACHED` as the owner does.
    pub async fn repo_claim(&self, id: &str, user: &str) -> bool {
        self.repo
            .claim(self.db.conn(), id, user, self.clock.now())
            .await
            .unwrap()
    }

    /// A deletable status to `DELETED`.
    pub async fn repo_retire(&self, id: &str) {
        assert!(
            self.repo
                .retire_deletable(self.db.conn(), id, self.clock.now())
                .await
                .unwrap()
        );
    }

    pub async fn repo_find(&self, id: &str) -> Option<oxb_mod_files::domain::File> {
        self.repo.find_by_id(self.db.conn(), id).await.unwrap()
    }
}
