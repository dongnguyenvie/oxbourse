//! The engine services of EXC-20, one binary each in `crates/bins/` (`oxb_bin_<service>`), and
//! the skeleton every one of them runs until its engine lands: it reports itself running, serves
//! `GET /healthz` on `PORT` and `GET /metrics` on `METRICS_PORT`, and stops on SIGTERM / Ctrl-C. `marketdata` runs
//! the index engine (`oxb_mod_marketdata::app::run_index_service`) on the shared components.
//!
//! `api` is not here: it is [`crate::run`] with [`crate::Role::api`].

use std::sync::Arc;

use oxb_kernel_config::{Config, EventLogDriver};
use oxb_kernel_http::{ShutdownBudget, shutdown_signal};
use oxb_kernel_platform::Deps;
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_marketdata::app::run_index_service;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::{AppRunError, MetricsSet, Runtime};
use oxb_mod_spot::app::matching_service::{
    MemorySnapshotStore, ObjectSnapshotStore, ShardMap, ShardSettings, SnapshotStore, run_shard,
};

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

/// The work of `service` until `stop` resolves. `matching` runs its spot and perp shards,
/// `ledger-writer` the spot writers, `risk` the mark, funding and liquidation loop (RSK-28); the
/// others are still the skeleton: they only wait.
pub(crate) async fn engine(
    service: Service,
    cfg: Config,
    metrics: oxb_infra_observability::Metrics,
    deps: Option<Deps>,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    tracing::info!(service = service.name(), "running");
    match (service, deps) {
        (Service::Marketdata, Some(deps)) => {
            let writer = MarketdataModule::new(&deps).writer();
            run_index_service(deps, writer, metrics, stop)
                .await
                .map_err(|e| AppRunError::component("marketdata", e))?;
        }
        (Service::Marketdata, None) => {
            return Err(AppRunError::component(
                "marketdata",
                "the engine needs the shared components",
            ));
        }
        (service, _) => engine_on_config(service, &cfg, stop).await?,
    }
    tracing::info!(service = service.name(), "stopped");
    Ok(())
}

/// The market-maker bot of `oxb_mod_paper` (EXC-20, PAP-10, PAP-11) on spot's and futures' use
/// cases and the index log. Disabled, it only waits, like the other skeleton services.
async fn mm_bot(
    cfg: &Config,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    let mm = crate::adapters::mm_config(cfg).map_err(|e| AppRunError::component("mm-bot", e))?;
    if !mm.enabled {
        tracing::info!("mm-bot disabled (MM_ENABLED is not true)");
        stop.await;
        return Ok(());
    }
    let rt = Runtime::build(cfg.clone()).await?;
    let orders = Arc::new(crate::adapters::PaperOrders::new(&rt.deps, cfg));
    let index = Arc::new(crate::adapters::PaperIndex::new(&rt.deps));
    oxb_mod_paper::mm_bot::run(mm, orders, index, stop).await;
    Ok(())
}

/// The risk service of `oxb_mod_futures` (EXC-20, RSK-28) on the market-data module's perp books.
async fn risk(
    cfg: &Config,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    let rt = Runtime::build(cfg.clone()).await?;
    let deps = &rt.deps;
    // the risk service runs no depth feed: the `api` publishes the perp books (FUT-20)
    let futures = crate::modules::futures::build(deps, MarketdataModule::new(deps).depth());
    let board = Arc::new(crate::adapters::FuturesBoard::new(Arc::clone(
        &deps.eventlog,
    )));
    let ran = futures.run_risk(deps, board, stop).await;
    drop(futures);
    rt.close(tokio::time::Instant::now() + std::time::Duration::from_secs(5))
        .await;
    ran.map_err(|e| AppRunError::component("risk", e.to_string()))
}

async fn engine_on_config(
    service: Service,
    cfg: &Config,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    match service {
        Service::Matching => matching(cfg, stop).await?,
        Service::LedgerWriter => ledger_writer(cfg, stop).await?,
        Service::MmBot => mm_bot(cfg, stop).await?,
        Service::Risk => risk(cfg, stop).await?,
        _ => stop.await,
    }
    Ok(())
}

/// With JetStream the engine snapshots live in object storage (EXC-24): a missing `S3_*` variable
/// stops the start with its name, not with the store's first failed request.
fn check_snapshot_storage(cfg: &Config) -> Result<(), AppRunError> {
    let s = &cfg.storage;
    let missing: Vec<&str> = [
        ("S3_BUCKET", s.bucket.is_none()),
        ("S3_ACCESS_KEY_ID", s.access_key_id.is_none()),
        (
            "S3_SECRET_ACCESS_KEY",
            s.secret_access_key
                .as_ref()
                .is_none_or(|k| k.expose().is_empty()),
        ),
    ]
    .into_iter()
    .filter_map(|(name, unset)| unset.then_some(name))
    .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(AppRunError::component(
        "matching",
        format!(
            "EVENTLOG_DRIVER=jetstream keeps engine snapshots in object storage: set {} (or use EVENTLOG_DRIVER=memory)",
            missing.join(", ")
        ),
    ))
}

/// The matching service (EXC-23, SPT-23..26, FUT-6): a spot and a perp [`run_shard`] per shard
/// `ENGINE_SHARDS` names, on the event log of `EVENTLOG_DRIVER`. Snapshots go to object storage with JetStream
/// and stay in memory with the memory log (which a restart loses too). The first shard that
/// fails stops the others.
async fn matching(
    cfg: &Config,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    let shards = ShardMap::from_config(&cfg.engine.shards)
        .map_err(|e| AppRunError::component("matching", e))?;
    let log = crate::drivers::eventlog(cfg).await?;
    let store: Arc<dyn SnapshotStore> = match cfg.engine.eventlog_driver {
        EventLogDriver::Memory => Arc::new(MemorySnapshotStore::new()),
        EventLogDriver::Jetstream => {
            check_snapshot_storage(cfg)?;
            Arc::new(ObjectSnapshotStore::new(Arc::new(
                crate::drivers::object_store(cfg)?,
            )))
        }
    };
    let (stop_tx, stop_rx) = watch::channel(false);
    let mut tasks = tokio::task::JoinSet::new();
    for shard in shards.shards() {
        // each shard number runs a spot and a perp engine (FUT-6): the spot and futures gateways
        // open only their own markets' symbols on them
        for base in [ShardSettings::spot(shard), ShardSettings::perp(shard)] {
            let settings = ShardSettings {
                snapshot_every: cfg.engine.snapshot_every,
                max_inflight: cfg.engine.max_inflight,
                ..base
            };
            tasks.spawn(run_shard(
                Arc::clone(&log),
                Arc::clone(&store),
                settings,
                crate::run::stopped(stop_rx.clone()),
            ));
        }
    }
    tracing::info!(shards = tasks.len(), "matching shards started");
    tokio::pin!(stop);
    let mut failure = None;
    loop {
        tokio::select! {
            () = &mut stop, if !*stop_tx.borrow() => {
                let _ = stop_tx.send(true);
            }
            done = tasks.join_next() => {
                let Some(done) = done else { break };
                let result = done
                    .map_err(|e| AppRunError::component("matching", e))
                    .and_then(|r| r.map_err(|e| AppRunError::component("matching", e)));
                match result {
                    Ok(report) => tracing::info!(?report, "matching shard ended"),
                    Err(e) => {
                        tracing::error!(error = %e, "matching shard failed; stopping the others");
                        failure.get_or_insert(e);
                    }
                }
                let _ = stop_tx.send(true);
            }
        }
    }
    failure.map_or(Ok(()), Err)
}

/// The spot module's `SpotWriter` over the ledger's `LedgerWriter` (ENG-583).
struct LedgerWriters {
    db: oxb_kernel_db::Db,
    clock: Arc<dyn oxb_kernel_core::Clock>,
    ledger: Arc<oxb_mod_ledger::Ledger>,
    log: Arc<dyn oxb_infra_eventlog::EventLog>,
}

#[async_trait::async_trait]
impl oxb_mod_spot::app::matching_service::ledger::SpotWriter for LedgerWriters {
    async fn run(
        &self,
        subject: oxb_infra_eventlog::Subject,
        decoder: Arc<dyn oxb_mod_ledger_port::EventDecoder>,
    ) -> Result<(), oxb_kernel_core::AppError> {
        oxb_mod_ledger::app::LedgerWriter::new(
            self.db.clone(),
            Arc::clone(&self.clock),
            Arc::clone(&self.ledger),
            Arc::clone(&self.log),
            subject,
            decoder,
        )
        .run()
        .await
    }
}

/// The ledger-writer service (EXC-20, LED-22, SPT-27): one writer per spot shard `ENGINE_SHARDS`
/// names, on the event log of `EVENTLOG_DRIVER` and the database, until `stop`.
async fn ledger_writer(
    cfg: &Config,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    let shards = ShardMap::from_config(&cfg.engine.shards)
        .map_err(|e| AppRunError::component("ledger-writer", e))?;
    let log = crate::drivers::eventlog(cfg).await?;
    let db = crate::drivers::lazy_db(cfg)?;
    let clock: Arc<dyn oxb_kernel_core::Clock> = Arc::new(oxb_kernel_core::SystemClock);
    let writer = Arc::new(LedgerWriters {
        ledger: Arc::new(oxb_mod_ledger::Ledger::new(Arc::clone(&clock))),
        db,
        clock,
        log,
    });
    let writers =
        oxb_mod_spot::app::matching_service::ledger::run_spot_writers(writer, shards.shards());
    tokio::select! {
        () = stop => Ok(()),
        done = writers => done.map_err(|e| AppRunError::component("ledger-writer", e)),
    }
}

/// Runs `service` as its own process (`DEPLOY_MODE=cluster`): `GET /healthz` on `PORT`,
/// `GET /metrics` on the internal `METRICS_PORT` only (ENG-40; not served when unset), the engine
/// until SIGTERM / Ctrl-C.
pub async fn run_service(cfg: Config, service: Service) -> Result<(), AppRunError> {
    let metrics = MetricsSet::new(&[service.name()])?;
    let engine_metrics = metrics
        .get(service.name())
        .cloned()
        .ok_or_else(|| AppRunError::component("metrics", "missing registry"))?;
    let port = cfg.http.port;
    let engine_cfg = cfg.clone();
    let budget = ShutdownBudget::from_config(&cfg);
    let rt = if service.needs_deps() {
        Some(Runtime::build(cfg).await?)
    } else {
        None
    };
    let deps = rt.as_ref().map(|rt| rt.deps.clone());
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    let metrics_listener = match engine_cfg.http.metrics_port {
        Some(p) => Some(tokio::net::TcpListener::bind(("0.0.0.0", p)).await?),
        None => None,
    };
    let (stop_tx, stop_rx) = watch::channel(false);
    tokio::spawn(async move {
        shutdown_signal().await;
        let _ = stop_tx.send(true);
    });
    let app = axum::Router::new().route("/healthz", axum::routing::get(|| async { "ok" }));
    tracing::info!(service = service.name(), port, "listening");
    let http = axum::serve(listener, app)
        .with_graceful_shutdown(crate::run::stopped(stop_rx.clone()))
        .into_future();
    let internal = {
        let stop = crate::run::stopped(stop_rx.clone());
        let router = metrics.router();
        async move {
            match metrics_listener {
                Some(l) => axum::serve(l, router).with_graceful_shutdown(stop).await,
                None => Ok(()),
            }
        }
    };
    let (http, internal, engine) = tokio::join!(
        http,
        internal,
        engine(
            service,
            engine_cfg,
            engine_metrics,
            deps,
            crate::run::stopped(stop_rx)
        )
    );
    if let Some(rt) = rt {
        rt.close(Instant::now() + budget.timeout).await;
    }
    http?;
    internal?;
    engine
}

#[cfg(test)]
mod tests {

    use std::time::Duration;

    use oxb_kernel_config::Vars;
    use oxb_mod_marketdata::MarketdataModule;
    use oxb_mod_marketdata::app::CandlesInput;

    use super::*;

    fn now_ms() -> i64 {
        chrono::Utc::now().timestamp_millis()
    }

    /// OXB-14.7: `marketdata` used to fall into `_ => stop.await`; it now runs the feeds and the
    /// index and folds each index tick into the index candles (MKD-2, MKD-11).
    #[tokio::test]
    async fn the_marketdata_service_runs_its_feeds_index_and_candles() {
        assert!(Service::Marketdata.needs_deps());
        let none = Config::from_vars(&Vars::default()).unwrap();
        let metrics = oxb_infra_observability::Metrics::new("marketdata").unwrap();
        assert!(
            engine(Service::Marketdata, none, metrics, None, async {})
                .await
                .is_err(),
            "without the shared components it fails instead of idling"
        );
        let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate up`)");
            return;
        };
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../infra/feeds/fixtures/btcusdt.jsonl"
        );
        let cfg = Config::from_vars(&Vars::from_pairs([
            ("DATABASE_URL", url.as_str()),
            ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
            ("SMTP_HOST", ""),
            (
                "APP_ENCRYPTION_KEY",
                "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
            ),
            ("MARKET_FEED", "replay"),
            ("MARKET_REPLAY_FILE", fixture),
            ("MARKET_REPLAY_SPEED", "1"),
            ("MARKET_REPLAY_LOOP", "true"),
            ("INDEX_SYMBOLS", "BTCUSDT"),
        ]))
        .unwrap();
        let rt = Runtime::build(cfg.clone()).await.unwrap();
        let from = now_ms() - 60_000;
        // the public streams as an `api` replica hears them (MKD-20)
        let heard = async |stream: &str| {
            rt.deps
                .pubsub
                .subscribe(&format!("realtime:stream:{stream}"))
                .await
                .unwrap()
        };
        let mut index_frames = heard("candles.index.BTCUSDT.1m").await;
        let mut trade_frames = heard("candles.BTCUSDT.1m").await;
        let metrics = oxb_infra_observability::Metrics::new("marketdata").unwrap();
        engine(
            Service::Marketdata,
            cfg,
            metrics,
            Some(rt.deps.clone()),
            tokio::time::sleep(Duration::from_secs(3)),
        )
        .await
        .unwrap();
        let out = MarketdataModule::new(&rt.deps)
            .writer()
            .candles(CandlesInput {
                symbol: "BTCUSDT".into(),
                interval: "1m".into(),
                kind: Some("index".into()),
                from,
                to: now_ms() + 60_000,
            })
            .await
            .unwrap();
        assert!(!out.candles.is_empty(), "the replayed index made candles");
        // MKD-25: index candles go out on their own stream, never on the one of trade candles
        let soon = Duration::from_millis(500);
        let frame = tokio::time::timeout(soon, index_frames.recv()).await;
        assert!(matches!(frame, Ok(Some(_))), "an index candle frame");
        let none = tokio::time::timeout(soon, trade_frames.recv()).await;
        assert!(none.is_err(), "no index candle on the trade stream");
    }
}
