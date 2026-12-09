//! Prometheus metrics (OBS-3): one [`Metrics`] registry per service, rendered on `GET /metrics`.

use axum::Router;
use axum::extract::State;
use axum::http::header;
use axum::routing::get;
use prometheus::{
    GaugeVec, HistogramOpts, HistogramVec, IntCounter, IntCounterVec, IntGauge, Opts, Registry,
    TextEncoder,
};

/// Failure creating or registering a metric.
pub type MetricsError = prometheus::Error;

/// Every OBS-3 family of one service. Cloning shares the same series.
#[derive(Clone)]
pub struct Metrics {
    registry: Registry,
    /// `oxb_http_requests_total{method,route,status}`
    pub http_requests: IntCounterVec,
    /// `oxb_http_request_duration_seconds{method,route}`
    pub http_duration: HistogramVec,
    /// `oxb_engine_command_lag_seconds{engine}`: queue wait before a command is applied.
    pub engine_command_lag: HistogramVec,
    /// `oxb_events_total{subject}`: events published or consumed.
    pub events: IntCounterVec,
    /// `oxb_book_depth{symbol,side}`: resting orders.
    pub book_depth: GaugeVec,
    /// `oxb_ledger_postings_total`
    pub ledger_postings: IntCounter,
    /// `oxb_reconciliation_drift{asset}`: absolute drift in minor units, 0 when balanced.
    pub reconciliation_drift: GaugeVec,
    /// `oxb_feed_staleness_seconds{feed}`: age of the newest price.
    pub feed_staleness: GaugeVec,
    /// `oxb_ws_clients`
    pub ws_clients: IntGauge,
    /// `oxb_ws_dropped_messages_total`
    pub ws_dropped: IntCounter,
}

impl Metrics {
    /// Registers every family under `service` (a constant `service` label).
    pub fn new(service: &str) -> Result<Self, MetricsError> {
        let registry = Registry::new_custom(Some("oxb".to_owned()), None)?;
        let svc = |name: &str, help: &str| Opts::new(name, help).const_label("service", service);
        let m = Self {
            http_requests: IntCounterVec::new(
                svc("http_requests_total", "HTTP requests"),
                &["method", "route", "status"],
            )?,
            http_duration: HistogramVec::new(
                HistogramOpts::new("http_request_duration_seconds", "HTTP latency")
                    .const_label("service", service),
                &["method", "route"],
            )?,
            engine_command_lag: HistogramVec::new(
                HistogramOpts::new("engine_command_lag_seconds", "Engine command lag")
                    .const_label("service", service),
                &["engine"],
            )?,
            events: IntCounterVec::new(svc("events_total", "Events per subject"), &["subject"])?,
            book_depth: GaugeVec::new(svc("book_depth", "Resting orders"), &["symbol", "side"])?,
            ledger_postings: IntCounter::with_opts(svc(
                "ledger_postings_total",
                "Ledger postings",
            ))?,
            reconciliation_drift: GaugeVec::new(
                svc("reconciliation_drift", "Reconciliation drift, minor units"),
                &["asset"],
            )?,
            feed_staleness: GaugeVec::new(
                svc("feed_staleness_seconds", "Age of the newest price"),
                &["feed"],
            )?,
            ws_clients: IntGauge::with_opts(svc("ws_clients", "Connected WebSocket clients"))?,
            ws_dropped: IntCounter::with_opts(svc(
                "ws_dropped_messages_total",
                "WebSocket messages dropped",
            ))?,
            registry,
        };
        m.registry.register(Box::new(m.http_requests.clone()))?;
        m.registry.register(Box::new(m.http_duration.clone()))?;
        m.registry
            .register(Box::new(m.engine_command_lag.clone()))?;
        m.registry.register(Box::new(m.events.clone()))?;
        m.registry.register(Box::new(m.book_depth.clone()))?;
        m.registry.register(Box::new(m.ledger_postings.clone()))?;
        m.registry
            .register(Box::new(m.reconciliation_drift.clone()))?;
        m.registry.register(Box::new(m.feed_staleness.clone()))?;
        m.registry.register(Box::new(m.ws_clients.clone()))?;
        m.registry.register(Box::new(m.ws_dropped.clone()))?;
        Ok(m)
    }

    /// The registry, for service-specific series.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Counts one finished request. `route` is the matched route template, never the raw path.
    pub fn record_request(&self, method: &str, route: &str, status: u16, seconds: f64) {
        self.http_requests
            .with_label_values(&[method, route, &status.to_string()])
            .inc();
        self.http_duration
            .with_label_values(&[method, route])
            .observe(seconds);
    }

    /// Prometheus text exposition of every series.
    pub fn render(&self) -> String {
        TextEncoder::new()
            .encode_to_string(&self.registry.gather())
            .unwrap_or_default()
    }

    /// A router with `GET /metrics`, to merge into a service's router.
    pub fn router(&self) -> Router {
        async fn handler(
            State(m): State<Metrics>,
        ) -> ([(header::HeaderName, &'static str); 1], String) {
            (
                [(
                    header::CONTENT_TYPE,
                    "text/plain; version=0.0.4; charset=utf-8",
                )],
                m.render(),
            )
        }
        Router::new()
            .route("/metrics", get(handler))
            .with_state(self.clone())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn renders_registered_series() {
        let m = Metrics::new("api").unwrap();
        m.record_request("GET", "/v1/orders", 200, 0.012);
        m.ws_clients.set(3);
        m.ledger_postings.inc();
        m.book_depth
            .with_label_values(&["BTC-USDT", "bid"])
            .set(5.0);
        let text = m.render();
        assert!(text.contains("oxb_http_requests_total"), "{text}");
        assert!(text.contains("service=\"api\""));
        assert!(text.contains("oxb_ws_clients"));
        assert!(text.contains("oxb_book_depth"));
    }

    #[tokio::test]
    async fn metrics_route_answers() {
        let m = Metrics::new("api").unwrap();
        m.ws_dropped.inc();
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let app = m.router();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        let res = reqwest::get(format!("http://{addr}/metrics"))
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        assert!(
            res.text()
                .await
                .unwrap()
                .contains("oxb_ws_dropped_messages_total")
        );
    }
}
