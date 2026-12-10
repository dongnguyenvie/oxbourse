//! The series of the index (MKD-3, MKD-14, OBS-3), registered on the service's registry.

use prometheus::{GaugeVec, IntCounterVec, IntGaugeVec, Opts, Registry};

use crate::{BreakerAction, BreakerStep};

/// Index series. Cloning shares the same series.
#[derive(Clone)]
pub struct IndexMetrics {
    /// `oxb_index_outliers_total{symbol,source}`: source prices excluded as outliers (MKD-3).
    pub outliers: IntCounterVec,
    /// `oxb_index_ticks_total{symbol,state}`: grid steps by outcome, `state` = `ok`, `degraded`,
    /// `missing` (no used source: nothing published, MKD-2) or `frozen` (breaker, MKD-14).
    pub ticks: IntCounterVec,
    /// `oxb_index_breaker_total{symbol,reason}`: breaker trips by reason (MKD-14).
    pub breaker: IntCounterVec,
    /// `oxb_index_frozen{symbol}`: 1 while the symbol's breaker is frozen, for staff alerting
    /// (MKD-14).
    pub frozen: IntGaugeVec,
    /// `oxb_feed_staleness_seconds{feed}` of the service's registry (OBS-3), when given: age of
    /// each source's newest price at the last grid step.
    pub feed_staleness: Option<GaugeVec>,
}

impl IndexMetrics {
    /// Registers the index series on `registry` (whose namespace adds the `oxb_` prefix).
    ///
    /// # Errors
    /// A series of the same name is already registered.
    pub fn new(registry: &Registry) -> Result<Self, prometheus::Error> {
        let outliers = IntCounterVec::new(
            Opts::new(
                "index_outliers_total",
                "Index source prices excluded as outliers",
            ),
            &["symbol", "source"],
        )?;
        let ticks = IntCounterVec::new(
            Opts::new("index_ticks_total", "Index grid steps by outcome"),
            &["symbol", "state"],
        )?;
        let breaker = IntCounterVec::new(
            Opts::new(
                "index_breaker_total",
                "Index circuit breaker trips by reason",
            ),
            &["symbol", "reason"],
        )?;
        let frozen = IntGaugeVec::new(
            Opts::new(
                "index_frozen",
                "1 while the index circuit breaker is frozen",
            ),
            &["symbol"],
        )?;
        registry.register(Box::new(outliers.clone()))?;
        registry.register(Box::new(ticks.clone()))?;
        registry.register(Box::new(breaker.clone()))?;
        registry.register(Box::new(frozen.clone()))?;
        Ok(Self {
            outliers,
            ticks,
            breaker,
            frozen,
            feed_staleness: None,
        })
    }

    /// Also sets the feed staleness gauge of the service registry.
    #[must_use]
    pub fn with_feed_staleness(mut self, gauge: GaugeVec) -> Self {
        self.feed_staleness = Some(gauge);
        self
    }

    /// Records one grid step of `symbol`: its outlier sources and what its breaker gave.
    pub fn record(&self, symbol: &str, outliers: &[String], b: &BreakerStep) {
        for source in outliers {
            self.outliers
                .with_label_values(&[symbol, source.as_str()])
                .inc();
        }
        let state = match &b.tick {
            None if b.frozen => "frozen",
            None => "missing",
            Some(t) if t.degraded => "degraded",
            Some(_) => "ok",
        };
        self.ticks.with_label_values(&[symbol, state]).inc();
        if let Some(ev) = &b.event
            && ev.breaker == BreakerAction::Tripped
        {
            self.breaker
                .with_label_values(&[symbol, ev.reason.as_str()])
                .inc();
        }
        self.frozen
            .with_label_values(&[symbol])
            .set(i64::from(b.frozen));
        if let (Some(gauge), Some(t)) = (&self.feed_staleness, &b.tick) {
            for s in &t.sources {
                let age = t.at_ms.saturating_sub(s.ts_ms).max(0);
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "a gauge is an f64; an approximate value is enough"
                )]
                gauge
                    .with_label_values(&[s.source.as_str()])
                    .set(age as f64 / 1000.0);
            }
        }
    }
}
