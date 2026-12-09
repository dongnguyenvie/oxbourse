//! Logging, tracing and error reporting of a binary (ENG-599, OBS-1, OBS-2): `LOG_LEVEL`, JSON
//! logs in production, OTLP traces when `OTEL_EXPORTER_OTLP_ENDPOINT` is set, Sentry when
//! `SENTRY_DSN` is set.

use oxb_kernel_config::Config;

/// Keeps Sentry and the OTLP exporter flushing until the process ends; hold it in `main`.
/// Dropping it flushes the pending spans.
pub struct ObservabilityGuard {
    otel: Option<oxb_infra_observability::OtelGuard>,
    sentry: oxb_infra_observability::SentryGuard,
}

impl std::fmt::Debug for ObservabilityGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObservabilityGuard")
            .field("otel", &self.otel.is_some())
            .field("sentry", &self.sentry.enabled())
            .finish()
    }
}

impl Drop for ObservabilityGuard {
    fn drop(&mut self) {
        if let Some(g) = self.otel.take() {
            g.shutdown();
        }
    }
}

/// Installs the log subscriber (with the OTLP layer of `service`) and Sentry from `cfg`.
/// `service` is the EXC-20 service name (`api`, `matching`, `single`, ...).
pub fn init_observability(
    cfg: &Config,
    service: &str,
) -> Result<ObservabilityGuard, crate::AppRunError> {
    let o = &cfg.observability;
    let otel = oxb_infra_observability::init_telemetry(
        &oxb_infra_observability::LogOptions::for_env(
            &o.log_level,
            cfg.is_production(),
            o.log_format.as_deref(),
        ),
        &format!("oxb-{service}"),
        o.otlp_endpoint.as_deref(),
    )
    .map_err(|e| crate::AppRunError::component("logging", e))?;
    let sentry = oxb_infra_observability::init_sentry(&oxb_infra_observability::SentryOptions {
        dsn: o
            .sentry_dsn
            .as_ref()
            .map(|s| s.expose().clone())
            .unwrap_or_default(),
        environment: o.sentry_environment.clone(),
        release: o.sentry_release.clone(),
        traces_sample_rate: o.sentry_traces_sample_rate.map(|r| r as f32),
        production: cfg.is_production(),
    })
    .map_err(|e| crate::AppRunError::component("sentry", e))?;
    Ok(ObservabilityGuard { otel, sentry })
}
