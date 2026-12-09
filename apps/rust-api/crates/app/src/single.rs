//! [`run_single`]: the `single` deploy of EXC-20, every service as a task of one process.
//!
//! The `api` (HTTP with the queue workers, [`crate::run_until`]) and each engine service of
//! [`Service::ALL`] run as tasks under one stop signal. SIGTERM / Ctrl-C stops them all, each in
//! its own shutdown steps; a task that fails or ends on its own stops the others too, and the
//! first error is the process's. One `GET /metrics` on `PORT` serves every service's registry,
//! each under its own `service` label.

use oxb_kernel_config::{Config, DeployMode};
use oxb_kernel_http::shutdown_signal;
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::run::{run_on, stopped};
use crate::service::engine;
use crate::{AppRunError, MetricsSet, Role, Runtime, Service, check_deploy};

/// Runs `api` and every engine service in this process until SIGTERM / Ctrl-C. The optional
/// services (`mm-bot`) run only when `with_optional`.
/// Refuses `DEPLOY_MODE=cluster`: a cluster runs one binary per service.
pub async fn run_single(cfg: Config, with_optional: bool) -> Result<(), AppRunError> {
    if cfg.drivers.deploy_mode != DeployMode::Single {
        return Err(AppRunError::component(
            "deploy",
            "oxb_bin_single needs DEPLOY_MODE=single; a cluster runs one binary per service",
        ));
    }
    let services: Vec<Service> = Service::ALL
        .into_iter()
        .filter(|s| with_optional || !s.optional())
        .collect();
    let mut names = vec!["api"];
    names.extend(services.iter().map(|s| s.name()));
    let metrics = MetricsSet::new(&names)?;

    let (stop_tx, stop_rx) = watch::channel(false);
    let signal_tx = stop_tx.clone();
    tokio::spawn(async move {
        shutdown_signal().await;
        let _ = signal_tx.send(true);
    });

    // One runtime for every task: the engines share the api's pub/sub, so the public frames of
    // the marketdata engine (MKD-20) reach the api's sockets; the event log is the process's one
    // log (BIN-20).
    let role = Role::api(true);
    check_deploy(&cfg, role.worker)?;
    let engine_cfg = cfg.clone();
    let rt = Runtime::build(cfg).await?;
    let deps = rt.deps.clone();
    let mut tasks: JoinSet<(&'static str, Result<(), AppRunError>)> = JoinSet::new();
    tasks.spawn(run_on(rt, role, metrics.clone(), stopped(stop_rx.clone())).map_named("api"));
    for s in services {
        let m = metrics
            .get(s.name())
            .cloned()
            .ok_or_else(|| AppRunError::component("metrics", "missing registry"))?;
        let d = s.needs_deps().then(|| deps.clone());
        tasks.spawn(
            engine(s, engine_cfg.clone(), m, d, stopped(stop_rx.clone())).map_named(s.name()),
        );
    }
    tracing::info!(services = names.len(), "single: all services started");

    let mut first: Option<AppRunError> = None;
    while let Some(done) = tasks.join_next().await {
        let (name, result) = match done {
            Ok(r) => r,
            Err(e) => ("task", Err(AppRunError::component("single", e))),
        };
        if !*stop_rx.borrow() {
            tracing::warn!(
                service = name,
                "service ended before shutdown; stopping the others"
            );
            let _ = stop_tx.send(true);
        }
        if let Err(e) = result {
            tracing::error!(service = name, error = %e, "service failed");
            first.get_or_insert(e);
        }
    }
    first.map_or(Ok(()), Err)
}

/// Tags a service future's result with its name.
trait MapNamed: std::future::Future<Output = Result<(), AppRunError>> + Sized {
    async fn map_named(self, name: &'static str) -> (&'static str, Result<(), AppRunError>) {
        (name, self.await)
    }
}

impl<F: std::future::Future<Output = Result<(), AppRunError>>> MapNamed for F {}
