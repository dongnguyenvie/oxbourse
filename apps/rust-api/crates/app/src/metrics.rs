//! [`MetricsSet`]: the Prometheus registries of the services one process runs, on one
//! `GET /metrics` (OBS-3). A process of one service has one registry; the `single` process has one
//! per service, each with its own `service` label, merged by family on render.

use std::collections::BTreeMap;

use axum::Router;
use axum::extract::State;
use axum::http::header;
use axum::routing::get;
use oxb_infra_observability::Metrics;
use prometheus::TextEncoder;
use prometheus::proto::MetricFamily;

use crate::AppRunError;

/// The registries served on one `GET /metrics`. Cloning shares the same series.
#[derive(Clone)]
pub struct MetricsSet(Vec<(String, Metrics)>);

impl MetricsSet {
    /// One [`Metrics`] per service name, in order.
    pub fn new(services: &[&str]) -> Result<Self, AppRunError> {
        services
            .iter()
            .map(|s| {
                Metrics::new(s)
                    .map(|m| ((*s).to_owned(), m))
                    .map_err(|e| AppRunError::component("metrics", e))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Self)
    }

    /// The registry of `service`, when this set has it.
    pub fn get(&self, service: &str) -> Option<&Metrics> {
        self.0.iter().find(|(s, _)| s == service).map(|(_, m)| m)
    }

    /// Prometheus text exposition of every series of every registry, one family block per name.
    /// The process-wide default registry is rendered too: a module registers there the series of
    /// work any service of the process may run, such as `oxb_ledger_reconciliation_drift`
    /// (LED-50, OBS-3).
    pub fn render(&self) -> String {
        let mut families: BTreeMap<String, MetricFamily> = BTreeMap::new();
        let gathered = self
            .0
            .iter()
            .map(|(_, m)| m.registry().gather())
            .chain(std::iter::once(prometheus::gather()));
        for set in gathered {
            for f in set {
                match families.get_mut(f.name()) {
                    Some(have) => have.mut_metric().extend(f.get_metric().iter().cloned()),
                    None => {
                        families.insert(f.name().to_owned(), f);
                    }
                }
            }
        }
        let families: Vec<MetricFamily> = families.into_values().collect();
        TextEncoder::new()
            .encode_to_string(&families)
            .unwrap_or_default()
    }

    /// A router with `GET /metrics`, to merge into a service's router.
    pub fn router(&self) -> Router {
        async fn handler(
            State(m): State<MetricsSet>,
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
