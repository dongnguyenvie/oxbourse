//! The series of the index (MKD-3, OBS-3), registered on the service's registry.

use prometheus::{GaugeVec, IntCounterVec, Opts, Registry};

use crate::Computed;

/// Index series. Cloning shares the same series.
#[derive(Clone)]
pub struct IndexMetrics {
    /// `oxb_index_outliers_total{symbol,source}`: source prices excluded as outliers (MKD-3).
    pub outliers: IntCounterVec,
    /// `oxb_index_ticks_total{symbol,state}`: grid steps by outcome, `state` = `ok`, `degraded`
    /// or `missing` (no fresh source: nothing published, MKD-2).
    pub ticks: IntCounterVec,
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
        registry.register(Box::new(outliers.clone()))?;
        registry.register(Box::new(ticks.clone()))?;
        Ok(Self {
            outliers,
            ticks,
            feed_staleness: None,
        })
    }

    /// Also sets the feed staleness gauge of the service registry.
    #[must_use]
    pub fn with_feed_staleness(mut self, gauge: GaugeVec) -> Self {
        self.feed_staleness = Some(gauge);
        self
    }

    /// Records one grid step of one symbol.
    pub fn record(&self, c: &Computed) {
        for source in &c.outliers {
            self.outliers
                .with_label_values(&[c.symbol.as_str(), source.as_str()])
                .inc();
        }
        let state = match &c.tick {
            None => "missing",
            Some(t) if t.degraded => "degraded",
            Some(_) => "ok",
        };
        self.ticks
            .with_label_values(&[c.symbol.as_str(), state])
            .inc();
        if let (Some(gauge), Some(t)) = (&self.feed_staleness, &c.tick) {
            for s in &t.sources {
                let age = t.at_ms.saturating_sub(s.ts_ms).max(0);
                #[allow(clippy::cast_precision_loss)]
                gauge
                    .with_label_values(&[s.source.as_str()])
                    .set(age as f64 / 1000.0);
            }
        }
    }
}
