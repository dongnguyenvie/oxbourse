//! `oxb_mod_admin`: the staff accounts of the admin console and their sign-in (spec
//! `accounts.md` ACC-80..ACC-86): email and password, mandatory TOTP with recovery codes,
//! lockout, staff sessions, and the `AdminValidator` the kernel `AdminAuth` guard calls. It holds
//! the role table and implements the one staff permission check every module calls through the
//! guards (ENG-71, ADM-6).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `AdminModule::with_sources` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_infra_events::{Delivery, listen};
use oxb_infra_queue::HandlerOptions;
use oxb_kernel_http::AlreadyBound;
use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};
use oxb_mod_ledger_port::{RECONCILIATION_DRIFTED, ReconciliationDrifted};
use oxb_mod_wallet_port::{
    CHAIN_DRIFTED, ChainDrifted, DEPOSIT_REORGED, DepositReorged, HOT_WALLET_OVER_LIMIT,
    HotWalletOverLimit,
};

use crate::app::{
    AdminTokenValidator, Components, Consumers, MetricSource, Metrics, MetricsComponents,
    NotificationsReadsProvider, StaffAccess, UseCases, WalletAlert,
};
use crate::domain::jobs::{
    METRICS_BACKFILL, METRICS_DAILY, METRICS_DAILY_CRON, METRICS_DAILY_SCHEDULE,
    MetricsBackfillPayload,
};

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "admin";

/// The use cases alone, without binding the staff validator into the guards.
fn build_cases(deps: &Deps, consumers: Consumers) -> Arc<UseCases> {
    Arc::new(UseCases::new(Components {
        repo: Arc::new(infra::PgStore),
        staff: Arc::new(infra::PgStore),
        audit_log: Arc::new(infra::PgStore),
        mail: deps.mail.clone(),
        web_url: deps.config.http.public_web_url.clone(),
        db: deps.db.clone(),
        clock: deps.clock.clone(),
        tokens: deps.tokens.clone(),
        hasher: deps.hasher.clone(),
        cipher: deps.cipher.clone(),
        audit: deps.audit.clone(),
        limiter: deps.ratelimit.clone(),
        guards: deps.guards.clone(),
        consumers,
    }))
}

/// The staff-account reads of the notifications module alone: its own build of the use cases (they
/// only wire structs), and the staff validator is not bound (only [`AdminModule::with_sources`]
/// binds it), so an adapter never builds a second admin module.
pub fn notifications_reads(deps: &Deps, consumers: Consumers) -> Arc<NotificationsReadsProvider> {
    Arc::new(NotificationsReadsProvider::new(build_cases(
        deps, consumers,
    )))
}

/// The admin module, built once at boot by `oxb_app::modules::admin`.
pub struct AdminModule {
    cases: Arc<UseCases>,
    metrics: Arc<Metrics>,
}

impl AdminModule {
    /// Wires the repository, the use cases and the dashboard metrics on the sources of the modules
    /// that own the counts (ENG-567; `oxb_app::adapters` builds them), and binds the staff validator
    /// and the staff permission check into the shared guards. Built once per process: a second build is a boot error (ENG-584).
    pub fn with_sources(
        deps: &Deps,
        consumers: Consumers,
        sources: Vec<Arc<dyn MetricSource>>,
    ) -> Result<Self, AlreadyBound> {
        let cases = build_cases(deps, consumers);
        deps.guards
            .bind_admin(Arc::new(AdminTokenValidator::new(cases.clone())))?;
        deps.guards
            .bind_staff_access(Arc::new(StaffAccess::new(cases.clone())))?;
        let metrics = Arc::new(Metrics::new(MetricsComponents {
            repo: Arc::new(infra::PgDailyMetrics),
            sources,
            db: deps.db.clone(),
            clock: deps.clock.clone(),
            jobs: deps.jobs.clone(),
            guards: deps.guards.clone(),
        }));
        Ok(Self { cases, metrics })
    }
}

impl AdminModule {
    /// The provider other modules record their staff actions with (`oxb_mod_admin_port`).
    pub fn audit_provider(&self) -> Arc<dyn crate::app::AuditProvider> {
        self.cases.audit_provider()
    }

    /// The staff-account reads of the notifications module (RB-5.5 adapts it).
    pub fn notifications_reads(&self) -> Arc<NotificationsReadsProvider> {
        Arc::new(NotificationsReadsProvider::new(self.cases.clone()))
    }
}

impl Module for AdminModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn mail_templates(&self) -> &'static [&'static str] {
        &["admin-invite", "ledger-drift-alert", "wallet-alert"]
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone(), self.metrics.clone())
    }

    fn jobs(&self, jobs: &mut JobRegistry, outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            let metrics = self.metrics.clone();
            jobs.register_typed(
                METRICS_DAILY,
                HandlerOptions::default(),
                move |_payload: serde_json::Value, _job| {
                    let metrics = metrics.clone();
                    async move { metrics.run_metrics_daily().await }
                },
            )?;
            jobs.schedule(
                METRICS_DAILY_SCHEDULE,
                METRICS_DAILY_CRON,
                METRICS_DAILY,
                &serde_json::Value::Null,
            )?;
        }
        {
            let metrics = self.metrics.clone();
            jobs.register_typed(
                METRICS_BACKFILL,
                HandlerOptions::default(),
                move |payload: MetricsBackfillPayload, _job| {
                    let metrics = metrics.clone();
                    async move { metrics.run_metrics_backfill(payload).await }
                },
            )?;
        }
        // ADM-42: an empty daily_metrics at start-up queues one backfill. `jobs` is called once at
        // boot by `oxb_app::run` (never by the offline OpenAPI export); the check runs beside it.
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            let metrics = self.metrics.clone();
            rt.spawn(async move { metrics.initial_backfill().await });
        }
        // LED-50, LED-53: the staff alert of a reconciliation run that recorded drift.
        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            NAME,
            RECONCILIATION_DRIFTED,
            move |e: ReconciliationDrifted, _: Delivery| {
                let cases = cases.clone();
                async move { cases.on_reconciliation_drifted(&e.run_id.to_string()).await }
            },
        )?;
        // WAL-36: the staff alerts of the wallet (WAL-12, WAL-34, WAL-35).
        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            NAME,
            DEPOSIT_REORGED,
            move |e: DepositReorged, _: Delivery| {
                let cases = cases.clone();
                async move {
                    cases
                        .on_wallet_alert(WalletAlert::DepositReorged, &e.deposit_id.to_string())
                        .await
                }
            },
        )?;
        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            NAME,
            HOT_WALLET_OVER_LIMIT,
            move |e: HotWalletOverLimit, _: Delivery| {
                let cases = cases.clone();
                async move {
                    cases
                        .on_wallet_alert(WalletAlert::HotWalletOverLimit, &e.network_id.to_string())
                        .await
                }
            },
        )?;
        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            NAME,
            CHAIN_DRIFTED,
            move |e: ChainDrifted, _: Delivery| {
                let cases = cases.clone();
                async move {
                    cases
                        .on_wallet_alert(WalletAlert::ChainDrifted, &e.network_id.to_string())
                        .await
                }
            },
        )?;
        // gen:jobs
        Ok(())
    }
}
