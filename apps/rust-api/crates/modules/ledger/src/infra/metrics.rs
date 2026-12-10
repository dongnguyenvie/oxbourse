//! The reconciliation series (LED-50, OBS-3), registered once per process in the Prometheus
//! default registry; `oxb_app::MetricsSet` renders that registry beside the per-service ones, so
//! the process that runs the job serves them on `GET /metrics`.

use std::sync::OnceLock;

use prometheus::{GaugeVec, IntCounterVec, IntGauge, Opts};

use crate::domain::reconcile::{Drift, RunStatus, totals};

struct Series {
    /// `oxb_ledger_reconciliation_drift{check,asset,book}`: absolute drift of the last finished
    /// run, minor units; a series is absent (reset) once a run finds it balanced.
    drift: GaugeVec,
    /// `oxb_ledger_reconciliation_runs_total{status}`: finished runs by status.
    runs: IntCounterVec,
    /// `oxb_ledger_reconciliation_last_completed_timestamp_seconds`: when the checks last
    /// completed (`ok` or `drift`), for a staleness alert.
    last_completed: IntGauge,
}

fn series() -> Option<&'static Series> {
    static SERIES: OnceLock<Option<Series>> = OnceLock::new();
    SERIES
        .get_or_init(|| {
            let build = || -> Result<Series, prometheus::Error> {
                let s = Series {
                    drift: GaugeVec::new(
                        Opts::new(
                            "oxb_ledger_reconciliation_drift",
                            "Ledger reconciliation drift of the last run, minor units",
                        ),
                        &["check", "asset", "book"],
                    )?,
                    runs: IntCounterVec::new(
                        Opts::new(
                            "oxb_ledger_reconciliation_runs_total",
                            "Finished ledger reconciliation runs",
                        ),
                        &["status"],
                    )?,
                    last_completed: IntGauge::new(
                        "oxb_ledger_reconciliation_last_completed_timestamp_seconds",
                        "Unix time the reconciliation checks last completed",
                    )?,
                };
                let r = prometheus::default_registry();
                r.register(Box::new(s.drift.clone()))?;
                r.register(Box::new(s.runs.clone()))?;
                r.register(Box::new(s.last_completed.clone()))?;
                Ok(s)
            };
            build()
                .map_err(
                    |e| tracing::warn!(error = %e, "ledger: reconciliation metrics not registered"),
                )
                .ok()
        })
        .as_ref()
}

/// Publishes the result of a run whose checks completed.
pub fn completed(drifts: &[Drift], at_unix: i64) {
    let Some(s) = series() else { return };
    s.drift.reset();
    for (check, asset, book, value) in totals(drifts) {
        let book = match book {
            oxb_mod_ledger_port::Book::Real => "real",
            oxb_mod_ledger_port::Book::Paper => "paper",
        };
        #[allow(
            clippy::cast_precision_loss,
            reason = "a gauge is an f64; an approximate value is enough"
        )]
        s.drift
            .with_label_values(&[check.label(), &asset.to_string(), book])
            .set(value as f64);
    }
    s.runs
        .with_label_values(&[RunStatus::of(drifts).label()])
        .inc();
    s.last_completed.set(at_unix);
}

/// Counts a run whose checks failed; the drift series keep the last completed result.
pub fn failed() {
    if let Some(s) = series() {
        s.runs.with_label_values(&[RunStatus::Failed.label()]).inc();
    }
}
