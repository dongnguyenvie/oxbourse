//! `oxb_kernel_platform`: what a module receives (ENG-584).
//!
//! - [`Deps`]: the config, the clock, the database and one `Arc<dyn Trait>` per component
//!   (ENG-587), passed explicitly: no service locator, no `static` state. `oxb_app` builds it from
//!   config with the driver of each component; a module keeps the fields it needs in its own
//!   structs and never names a driver type.
//! - [`Module`]: what `oxb_app` needs from `modules/<m>`: its routes and contract
//!   ([`Module::router`], [`Module::openapi`]), its job handlers, schedules and event listeners
//!   ([`Module::jobs`]), its seeder ([`Module::seed`]) and the tasks a worker process runs for
//!   its whole life ([`Module::background`]).
//!
//! A module's constructor is `new(deps: &Deps, providers: Providers) -> Self`, where `Providers`
//! is a plain struct of `Arc<dyn ConsumerTrait>` with non-optional fields (ENG-583): a provider the
//! wiring forgets is a compile error, never a runtime `None`.
//!
//! In the offline build (`oxb_bin_cli openapi`) every component is a memory or log driver and the
//! pool is lazy: a module's `new` and `router` must not query, enqueue or dial anything.

#![deny(missing_docs)]
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use oxb_kernel_config::Config;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::Db;

pub use oxb_infra_events::Router as EventRouter;
pub use oxb_infra_queue::{JobRegistry, QueueError};
pub use oxb_kernel_http::ModuleRouter;

/// The dependencies of every module. Cheap to clone (every field is an `Arc` or a pool handle).
#[derive(Clone)]
pub struct Deps {
    /// The whole environment, read once at boot (ENG-591).
    pub config: Arc<Config>,
    /// The Postgres pool (lazy: built without connecting).
    pub db: Db,
    /// Clock.
    pub clock: Arc<dyn Clock>,
    /// Cache.
    pub cache: Arc<dyn oxb_infra_cache::Cache>,
    /// Realtime fan-out only (ENG-36); domain events go through [`Deps::events`].
    pub pubsub: Arc<dyn oxb_infra_pubsub::PubSub>,
    /// Publishes domain events into the outbox on the caller's transaction (ENG-589); listeners
    /// register in [`Module::jobs`].
    pub events: Arc<dyn oxb_infra_events::Publisher>,
    /// Enqueues background jobs (ENG-588).
    pub jobs: Arc<dyn oxb_infra_queue::Queue>,
    /// Ratelimit.
    pub ratelimit: Arc<dyn oxb_infra_ratelimit::Limiter>,
    /// Tokens.
    pub tokens: Arc<dyn oxb_infra_security::TokenProvider>,
    /// Password hashing, bounded per process (ENG-602).
    pub hasher: Arc<dyn oxb_infra_security::PasswordHashing>,
    /// Cipher.
    pub cipher: Arc<dyn oxb_infra_security::Cipher>,
    /// Storage.
    pub storage: Arc<dyn oxb_infra_storage::ObjectStore>,
    /// The raw mailer (one message).
    pub mailer: Arc<dyn oxb_infra_mailer::Mailer>,
    /// Renders a template of `packages/email` and sends it through [`Deps::mailer`].
    pub mail: Arc<oxb_infra_mailer::TemplatedMailer>,
    /// Push.
    pub push: Arc<dyn oxb_infra_push::Sender>,
    /// Audit.
    pub audit: Arc<dyn oxb_infra_audit::AuditWriter>,
    /// Analytics.
    pub analytics: Arc<dyn oxb_infra_observability::Analytics>,
    /// Sends realtime events to members and rooms, on every process.
    pub realtime: Arc<dyn oxb_infra_realtime::Sender>,
    /// Ends a member's sockets (sign-out, ban; ENG-37).
    pub realtime_closer: Arc<dyn oxb_infra_realtime::Closer>,
    /// The hub itself: the realtime module (the `/v1/realtime` upgrade) and the publishers of
    /// public streams (`StreamSender`, MKD-20) use it.
    pub hub: Arc<oxb_infra_realtime::Hub>,
    /// The wallet's transaction signer (WAL-30): `mock` (public Anvil test keys, refused in
    /// production, WAL-31) or `remote` (an external signer or KMS), per `SIGNER`. It holds or
    /// reaches the keys; the wallet only asks it for addresses and signatures.
    pub signer: Arc<dyn oxb_infra_signer::Signer>,
    /// The engines' event log (EXC-21): in-process in single mode, JetStream in a cluster. The
    /// gateways append commands and read outcomes on it, and the index ticks live on it (MKD-4).
    pub eventlog: Arc<dyn oxb_infra_eventlog::EventLog>,
    /// The member and staff validators of the `MemberAuth` / `AdminAuth` extractors, bound late:
    /// auth binds the member one, admin the staff one.
    pub guards: Arc<oxb_kernel_http::Guards>,
}

impl std::fmt::Debug for Deps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Deps")
            .field("app_env", &self.config.app.app_env)
            .finish_non_exhaustive()
    }
}

/// What [`Module::seed`] returns.
pub type SeedFuture<'a> = Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>>;

/// A task a module runs for the life of a worker process ([`Module::background`]).
pub type BackgroundTask = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// What `oxb_app` needs from `modules/<m>` (ENG-582, ENG-584). Built once at boot by its
/// registration file `oxb_app::modules::<m>`.
pub trait Module: Send + Sync {
    /// The module name (`appconfig`, `auth`): the tag of its operations and its job lane.
    fn name(&self) -> &'static str;

    /// The module's routes and their contract, its state applied; `oxb_app` nests them under `/v1`.
    fn router(&self) -> ModuleRouter;

    /// Routes served outside `/v1` and outside the contract, such as the compat API (XAP-30);
    /// `oxb_app` merges them under the same middleware stack.
    fn extra_router(&self) -> Option<oxb_kernel_http::Router> {
        None
    }

    /// Binds the module's job handlers, schedules and event listeners. `outbox` routes a listener
    /// to the relay: pass it to `oxb_infra_events::listen`.
    fn jobs(&self, _jobs: &mut JobRegistry, _outbox: &dyn EventRouter) -> Result<(), QueueError> {
        Ok(())
    }

    /// The module's part of the contract alone (its paths and schemas, not nested under `/v1`).
    fn openapi(&self) -> utoipa::openapi::OpenApi {
        let (_, doc) = self.router().split_for_parts();
        doc
    }

    /// The mail templates of `packages/email` the module sends: the boot refuses a build whose
    /// embedded export lacks one (ENG-601).
    fn mail_templates(&self) -> &'static [&'static str] {
        &[]
    }

    /// Tasks the worker role spawns at boot and aborts at shutdown (an event-log consumer that
    /// keeps its cursor in the database, so an abort between two transactions loses nothing).
    /// Each must survive its own errors (retry, back off); one that returns is not restarted.
    /// Called once per process, never by the offline build.
    fn background(&self) -> Vec<BackgroundTask> {
        Vec::new()
    }

    /// Tasks an HTTP process that does not run the workers (`oxb_bin_api --worker=false`) spawns
    /// at boot and aborts at shutdown: they keep the in-memory views its reads are served from
    /// (ENG-584). They publish and write nothing, since the workers' [`Module::background`] tasks
    /// do; a process never runs both. Each must survive its own errors, as there.
    fn views(&self) -> Vec<BackgroundTask> {
        Vec::new()
    }

    /// Writes the module's reference data (`oxb_bin_cli seed`); idempotent. Most modules have none.
    fn seed(&self) -> SeedFuture<'_> {
        Box::pin(async { Ok(()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxb_kernel_http::{OpenApiRouter, routes};

    /// A route the test module serves, to give its router one path.
    #[utoipa::path(get, path = "/ping", responses((status = 200, description = "pong")))]
    async fn ping() -> &'static str {
        "pong"
    }

    /// A module that overrides only the required methods, so the defaults are what runs.
    struct Bare;

    impl Module for Bare {
        fn name(&self) -> &'static str {
            "bare"
        }

        fn router(&self) -> ModuleRouter {
            OpenApiRouter::new().routes(routes!(ping))
        }
    }

    struct NoRoutes;

    impl EventRouter for NoRoutes {
        fn route(&self, _lane: &str, _topic: &str) {
            panic!("a default `jobs` must not route any listener");
        }
    }

    #[test]
    fn openapi_matches_router() {
        let module = Bare;
        let (_, from_router) = module.router().split_for_parts();
        let doc = module.openapi();
        let paths: Vec<_> = doc.paths.paths.keys().cloned().collect();
        assert_eq!(paths, vec!["/ping".to_owned()]);
        assert_eq!(
            paths,
            from_router.paths.paths.keys().cloned().collect::<Vec<_>>()
        );
    }

    #[tokio::test]
    async fn module_defaults_are_noops() {
        let module = Bare;
        let mut jobs = JobRegistry::new();
        module
            .jobs(&mut jobs, &NoRoutes)
            .expect("default jobs succeeds");
        let shown = format!("{jobs:?}");
        assert!(shown.contains("handlers: []"), "{shown}");
        assert!(shown.contains("schedules: []"), "{shown}");
        module.seed().await.expect("default seed succeeds");
    }
}
