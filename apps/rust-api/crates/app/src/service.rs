//! The engine services of EXC-20, one binary each in `crates/bins/` (`oxb_bin_<service>`): each
//! reports itself running, serves `GET /healthz` and `GET /metrics` on `PORT`, and stops on
//! SIGTERM / Ctrl-C. `marketdata` runs its engine ([`crate::marketdata`]) on the shared
//! components; the others are skeletons until theirs land.
//!
//! `api` is not here: it is [`crate::run`] with [`crate::Role::api`].

use oxb_kernel_config::Config;
use oxb_kernel_http::{ShutdownBudget, shutdown_signal};
use oxb_kernel_platform::Deps;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::{AppRunError, MetricsSet, Runtime};

/// An engine service of EXC-20.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    /// Spot and perp order books, sharded by symbol.
    Matching,
    /// Margin, mark, liquidation and funding, sharded by symbol.
    Risk,
    /// Binary option rounds and settlement.
    Binary,
    /// Price feeds into the index.
    Marketdata,
    /// Applies engine events to the Postgres ledger.
    LedgerWriter,
    /// Chain watcher, withdrawals, signer client.
    Wallet,
    /// The optional market-maker bot.
    MmBot,
}

impl Service {
    /// Every engine service, in the order `single` starts them.
    pub const ALL: [Service; 7] = [
        Service::LedgerWriter,
        Service::Marketdata,
        Service::Matching,
        Service::Risk,
        Service::Binary,
        Service::Wallet,
        Service::MmBot,
    ];

    /// The EXC-20 name: the `service` label of its metrics and its OTLP `service.name` suffix.
    pub fn name(self) -> &'static str {
        match self {
            Service::Matching => "matching",
            Service::Risk => "risk",
            Service::Binary => "binary",
            Service::Marketdata => "marketdata",
            Service::LedgerWriter => "ledger-writer",
            Service::Wallet => "wallet",
            Service::MmBot => "mm-bot",
        }
    }

    /// Whether `single` runs it only on request (`oxb_bin_single --mm-bot`).
    pub fn optional(self) -> bool {
        self == Service::MmBot
    }
}

impl Service {
    /// Whether its engine runs on the shared components ([`Deps`]): the `marketdata` service
    /// (feeds, index, candles, public streams).
    pub fn needs_deps(self) -> bool {
        self == Service::Marketdata
    }
}

/// The work of `service` until `stop` resolves: the `marketdata` engine
/// ([`crate::marketdata::run`]) on `deps`; the others are skeletons that only wait.
pub(crate) async fn engine(
    service: Service,
    metrics: oxb_infra_observability::Metrics,
    deps: Option<Deps>,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    tracing::info!(service = service.name(), "running");
    match (service, deps) {
        (Service::Marketdata, Some(deps)) => crate::marketdata::run(deps, metrics, stop).await?,
        (Service::Marketdata, None) => {
            return Err(AppRunError::component(
                "marketdata",
                "the engine needs the shared components",
            ));
        }
        _ => stop.await,
    }
    tracing::info!(service = service.name(), "stopped");
    Ok(())
}

/// Runs `service` as its own process (`DEPLOY_MODE=cluster`): `GET /healthz` and `GET /metrics`
/// on `PORT`, the engine until SIGTERM / Ctrl-C.
pub async fn run_service(cfg: Config, service: Service) -> Result<(), AppRunError> {
    let metrics = MetricsSet::new(&[service.name()])?;
    let engine_metrics = metrics
        .get(service.name())
        .cloned()
        .ok_or_else(|| AppRunError::component("metrics", "missing registry"))?;
    let port = cfg.http.port;
    let budget = ShutdownBudget::from_config(&cfg);
    let rt = if service.needs_deps() {
        Some(Runtime::build(cfg).await?)
    } else {
        None
    };
    let deps = rt.as_ref().map(|rt| rt.deps.clone());
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    let (stop_tx, stop_rx) = watch::channel(false);
    tokio::spawn(async move {
        shutdown_signal().await;
        let _ = stop_tx.send(true);
    });
    let app = metrics
        .router()
        .route("/healthz", axum::routing::get(|| async { "ok" }));
    tracing::info!(service = service.name(), port, "listening");
    let http = axum::serve(listener, app)
        .with_graceful_shutdown(crate::run::stopped(stop_rx.clone()))
        .into_future();
    let (http, engine) = tokio::join!(
        http,
        engine(service, engine_metrics, deps, crate::run::stopped(stop_rx))
    );
    if let Some(rt) = rt {
        rt.close(Instant::now() + budget.timeout).await;
    }
    http?;
    engine
}
