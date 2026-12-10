//! [`Runtime`]: the [`Deps`] of the process built from config, with the driver of each component
//! (ENG-584, ENG-587), and what the process closes at shutdown.
//!
//! Providers are plain structs of `Arc<dyn Trait>`: a module takes the fields it needs. Nothing
//! dials at build time but the redis drivers and the redis / postgres queue, which `QUEUE_DRIVER`,
//! `CACHE_DRIVER` and `PUBSUB_DRIVER` ask for; the database is a lazy pool that opens its first
//! connection on first use, so the API boots (`/readyz` 503) while Postgres is down.

use std::sync::Arc;
use std::time::Duration;

use oxb_infra_eventlog::EventLog;
use oxb_infra_eventlog::jetstream::JetStreamEventLog;
use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_infra_events::{MemoryOutbox, Outbox, PostgresOutbox};
use oxb_infra_queue::{PostgresOptions, Queue, QueueDriver, QueueService, RedisOptions};
use oxb_infra_realtime::{Hub, HubConfig};
use oxb_infra_security::{Claims, Token, TokenError, TokenProvider};
use oxb_kernel_config::{Config, Driver, EventLogDriver, Secret, SignerDriver};
use oxb_kernel_core::{Clock, SystemClock};
use oxb_kernel_db::{Db, DbOptions};
use oxb_kernel_platform::Deps;
use tokio::time::Instant;

use crate::AppRunError;

/// Entries of the in-process cache.
const MEMORY_CACHE_CAPACITY: u64 = 100_000;

/// The built process: the [`Deps`] handed to modules, the queue's worker role and the outbox the
/// relay drains.
pub struct Runtime {
    /// What modules receive.
    pub deps: Deps,
    /// The queue component, for the worker role ([`QueueService::start`]).
    pub queue: QueueService,
    /// The events outbox: the publisher in [`Deps::events`], the router of every module's
    /// listeners and what the relay drains.
    pub outbox: Arc<dyn Outbox>,
}

impl std::fmt::Debug for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runtime")
            .field("queue", &self.queue)
            .finish_non_exhaustive()
    }
}

/// The parts that differ between the online and the offline build.
struct Drivers {
    cache: Arc<dyn oxb_infra_cache::Cache>,
    pubsub: Arc<dyn oxb_infra_pubsub::PubSub>,
    queue: QueueService,
    outbox: Arc<dyn Outbox>,
    mailer: Arc<dyn oxb_infra_mailer::Mailer>,
    audit: Arc<dyn oxb_infra_audit::AuditWriter>,
    analytics: Arc<dyn oxb_infra_observability::Analytics>,
    eventlog: Arc<dyn EventLog>,
}

impl Runtime {
    /// The process build: each component on the driver its config names.
    pub async fn build(cfg: Config) -> Result<Self, AppRunError> {
        let db = lazy_db(&cfg)?;
        let cache: Arc<dyn oxb_infra_cache::Cache> = match cfg.drivers.cache {
            Driver::Memory => Arc::new(oxb_infra_cache::memory::MemoryCache::new(
                MEMORY_CACHE_CAPACITY,
            )),
            Driver::Redis => Arc::new(
                oxb_infra_cache::redis_driver::RedisCache::connect(
                    redis_url(&cfg)?,
                    &cfg.redis.key_prefix,
                )
                .await
                .map_err(|e| AppRunError::component("cache", e))?,
            ),
            Driver::Postgres => return Err(unsupported("cache", "CACHE_DRIVER")),
        };
        let pubsub: Arc<dyn oxb_infra_pubsub::PubSub> = match cfg.drivers.pubsub {
            Driver::Memory => Arc::new(oxb_infra_pubsub::memory::MemoryPubSub::new(
                oxb_infra_pubsub::DEFAULT_BUFFER,
            )),
            Driver::Redis => Arc::new(
                oxb_infra_pubsub::redis_driver::RedisPubSub::connect(
                    redis_url(&cfg)?,
                    &cfg.redis.key_prefix,
                    oxb_infra_pubsub::DEFAULT_BUFFER,
                )
                .await
                .map_err(|e| AppRunError::component("pubsub", e))?,
            ),
            Driver::Postgres => return Err(unsupported("pubsub", "PUBSUB_DRIVER")),
        };
        let queue = match cfg.drivers.queue {
            Driver::Memory => QueueService::memory(),
            Driver::Postgres => {
                QueueService::connect(QueueDriver::Postgres(PostgresOptions::new(
                    cfg.db.url.expose().as_str(),
                )))
                .await?
            }
            Driver::Redis => {
                QueueService::connect(QueueDriver::Redis(RedisOptions::new(
                    redis_url(&cfg)?,
                    cfg.redis.key_prefix.as_str(),
                )))
                .await?
            }
        };
        let jobs: Arc<dyn Queue> = Arc::new(queue.clone());
        let outbox: Arc<dyn Outbox> = Arc::new(PostgresOutbox::new(db.clone(), jobs));
        let mailer = mailer(&cfg)?;
        let analytics = analytics(&cfg)?;
        let eventlog = eventlog(&cfg).await?;
        let drivers = Drivers {
            cache,
            pubsub,
            queue,
            outbox,
            mailer,
            audit: Arc::new(oxb_infra_audit::PostgresAuditWriter),
            analytics,
            eventlog,
        };
        Self::assemble(cfg, db, drivers)
    }

    /// The offline build (`oxb_bin_cli openapi`, tools): memory and log drivers, a lazy pool,
    /// nothing dialled, nothing sent.
    pub fn offline(cfg: Config) -> Result<Self, AppRunError> {
        let db = lazy_db(&cfg)?;
        let queue = QueueService::memory();
        let jobs: Arc<dyn Queue> = Arc::new(queue.clone());
        let mailer: Arc<dyn oxb_infra_mailer::Mailer> = Arc::new(oxb_infra_mailer::LogMailer);
        let drivers = Drivers {
            cache: Arc::new(oxb_infra_cache::memory::MemoryCache::new(1_000)),
            pubsub: Arc::new(oxb_infra_pubsub::memory::MemoryPubSub::new(
                oxb_infra_pubsub::DEFAULT_BUFFER,
            )),
            queue,
            outbox: Arc::new(MemoryOutbox::new(Some(jobs))),
            mailer,
            audit: Arc::new(oxb_infra_audit::MemoryAuditWriter::new()),
            analytics: Arc::new(oxb_infra_observability::NoopAnalytics),
            eventlog: Arc::new(MemoryEventLog::new()),
        };
        Self::assemble(cfg, db, drivers)
    }

    fn assemble(cfg: Config, db: Db, d: Drivers) -> Result<Self, AppRunError> {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let hub = Hub::new(
            Arc::clone(&d.pubsub),
            HubConfig {
                max_sockets_per_member: cfg.realtime.max_sockets_per_member as usize,
                allowed_origins: cfg.http.cors_allowed_origins.clone(),
                client_queue: cfg.realtime.client_queue as usize,
                slow_after: cfg.realtime.slow_after,
                max_anon_per_ip: cfg.realtime.anon_max_per_ip as usize,
                max_anon_total: cfg.realtime.anon_max_total as usize,
                ..HubConfig::default()
            },
        );
        let cipher = oxb_infra_security::AesGcmCipher::new(secret(&cfg.auth.encryption_key))
            .map_err(|e| AppRunError::component("cipher", e))?;
        let push = push(&cfg)?;
        let storage = object_store(&cfg)?;
        let mail = Arc::new(oxb_infra_mailer::TemplatedMailer::new(
            oxb_infra_mailer::Renderer::embedded(),
            Arc::clone(&d.mailer),
        ));
        // Argon2id behind a semaphore: bounded memory, fast 503 when saturated (ENG-602).
        let hasher = Arc::new(oxb_infra_security::BoundedHasher::new(
            Arc::new(oxb_infra_security::Argon2idHasher::new(
                oxb_infra_security::Params::default(),
            )),
            oxb_infra_security::Bounds {
                concurrency: cfg.limits.password_hash_concurrency,
                max_wait: cfg.limits.password_hash_max_wait,
            },
        ));
        let signer = signer(&cfg)?;
        let deps = Deps {
            signer,
            tokens: tokens(&cfg)?,
            config: Arc::new(cfg),
            db,
            clock,
            ratelimit: Arc::new(oxb_infra_ratelimit::FixedWindow::new(
                Arc::clone(&d.cache),
                "",
            )),
            cache: d.cache,
            pubsub: d.pubsub,
            events: Arc::clone(&d.outbox) as Arc<dyn oxb_infra_events::Publisher>,
            jobs: Arc::new(d.queue.clone()),
            hasher,
            cipher: Arc::new(cipher),
            storage: Arc::new(storage),
            mailer: d.mailer,
            mail,
            push,
            audit: d.audit,
            analytics: d.analytics,
            realtime: Arc::clone(&hub) as Arc<dyn oxb_infra_realtime::Sender>,
            realtime_closer: Arc::clone(&hub) as Arc<dyn oxb_infra_realtime::Closer>,
            hub,
            guards: Arc::new(oxb_kernel_http::Guards::new()),
            eventlog: d.eventlog,
        };
        Ok(Self {
            deps,
            queue: d.queue,
            outbox: d.outbox,
        })
    }

    /// Closes what the process owns, in reverse build order, each within what is left of
    /// `deadline` (the last step of ENG-599). The hub and the queue workers are closed before by
    /// [`run`](crate::run) in their own steps.
    pub async fn close(self, deadline: Instant) {
        let d = self.deps;
        step("analytics", deadline, async {
            d.analytics.close().await;
            Ok::<(), String>(())
        })
        .await;
        step("pubsub", deadline, async {
            d.pubsub.close().await.map_err(|e| e.to_string())
        })
        .await;
        step("cache", deadline, async {
            d.cache.close().await.map_err(|e| e.to_string())
        })
        .await;
        step("db", deadline, async {
            d.db.close().await;
            Ok::<(), String>(())
        })
        .await;
    }
}

/// Runs one close step within what is left of `deadline`; logs a failure or a timeout.
pub(crate) async fn step(
    name: &'static str,
    deadline: Instant,
    fut: impl Future<Output = Result<(), String>>,
) {
    match tokio::time::timeout_at(deadline, fut).await {
        Ok(Ok(())) => tracing::debug!(component = name, "closed"),
        Ok(Err(e)) => tracing::warn!(component = name, error = %e, "close failed"),
        Err(_) => tracing::warn!(
            component = name,
            "close: past the shutdown deadline, dropped"
        ),
    }
}

pub(crate) fn lazy_db(cfg: &Config) -> Result<Db, AppRunError> {
    let mut o = DbOptions::new(cfg.db.url.expose().as_str());
    o.max_connections = cfg.db.max_open_conns.max(1);
    // A lazy pool keeps no idle connection at boot: the process starts with Postgres down and
    // `/readyz` reports it.
    o.min_connections = 0;
    o.max_lifetime = Some(cfg.db.conn_max_lifetime).filter(|d| !d.is_zero());
    o.statement_timeout = Some(cfg.db.statement_timeout).filter(|d| !d.is_zero());
    o.acquire_timeout = Duration::from_secs(5);
    Db::connect_lazy(&o).map_err(|e| AppRunError::component("db", e))
}

/// The S3 object store of `S3_*` (files, engine snapshots).
pub fn object_store(cfg: &Config) -> Result<oxb_infra_storage::s3::S3Store, AppRunError> {
    oxb_infra_storage::s3::S3Store::new(oxb_infra_storage::s3::S3Options {
        bucket: cfg.storage.bucket.clone().unwrap_or_default(),
        region: cfg.storage.region.clone(),
        access_key_id: cfg.storage.access_key_id.clone(),
        secret_access_key: cfg
            .storage
            .secret_access_key
            .as_ref()
            .map(|s| s.expose().clone()),
        endpoint: cfg.storage.endpoint.clone(),
        key_prefix: cfg.storage.key_prefix.clone(),
    })
    .map_err(|e| AppRunError::component("storage", e))
}

/// The memory event log of the process: `single` runs the api and the engines as tasks of one
/// process (EXC-20), so every [`Runtime`] and engine service of it must see the same log.
static MEMORY_EVENTLOG: std::sync::OnceLock<Arc<MemoryEventLog>> = std::sync::OnceLock::new();

/// The event log `EVENTLOG_DRIVER` names (EXC-21): the process's one memory log, or a JetStream
/// connection to `NATS_URL`.
pub async fn eventlog(cfg: &Config) -> Result<Arc<dyn EventLog>, AppRunError> {
    match cfg.engine.eventlog_driver {
        EventLogDriver::Memory => {
            let log = MEMORY_EVENTLOG.get_or_init(|| Arc::new(MemoryEventLog::new()));
            Ok(Arc::clone(log) as Arc<dyn EventLog>)
        }
        EventLogDriver::Jetstream => {
            let url = secret(&cfg.engine.nats_url);
            let log = JetStreamEventLog::connect(url)
                .await
                .map_err(|e| AppRunError::component("eventlog", e))?;
            Ok(Arc::new(log))
        }
    }
}

/// The wallet signer of `SIGNER` (WAL-30). Production refuses `mock` (WAL-31; the config check
/// refuses it first); `remote` builds its HTTP client without dialling.
fn signer(cfg: &Config) -> Result<Arc<dyn oxb_infra_signer::Signer>, AppRunError> {
    let fail = |e: oxb_infra_signer::SignerError| AppRunError::component("signer", e);
    let signer: Arc<dyn oxb_infra_signer::Signer> = match cfg.signer.driver {
        SignerDriver::Mock => Arc::new(oxb_infra_signer::mock::MockSigner::new().map_err(fail)?),
        SignerDriver::Remote => Arc::new(
            oxb_infra_signer::remote::RemoteSigner::new(oxb_infra_signer::remote::RemoteOptions {
                url: cfg.signer.remote_url.clone().unwrap_or_default(),
                secret: secret(&cfg.signer.remote_secret).as_bytes().to_vec(),
                timeout: cfg.signer.remote_timeout,
            })
            .map_err(fail)?,
        ),
    };
    oxb_infra_signer::ensure_allowed(signer.driver(), cfg.is_production()).map_err(fail)?;
    Ok(signer)
}

fn secret(s: &Option<Secret<String>>) -> &str {
    s.as_ref().map(|s| s.expose().as_str()).unwrap_or("")
}

fn redis_url(cfg: &Config) -> Result<&str, AppRunError> {
    match secret(&cfg.redis.url) {
        "" => Err(AppRunError::component("redis", "REDIS_URL is not set")),
        url => Ok(url),
    }
}

fn unsupported(component: &'static str, var: &str) -> AppRunError {
    AppRunError::component(
        component,
        format!("{var}=postgres is not a driver of {component}"),
    )
}

/// The JWT provider. Outside production with both JWT keys empty, a throwaway RS256 pair is made at
/// boot (ENG-576): access tokens end at restart. Otherwise without `JWT_PUBLIC_KEY` a provider that
/// refuses every token, so the process (and `cli openapi`) boots and auth answers 401 (production
/// refuses the empty keys in `oxb_kernel_config`).
fn tokens(cfg: &Config) -> Result<Arc<dyn TokenProvider>, AppRunError> {
    let private = secret(&cfg.auth.jwt_private_key);
    let public = secret(&cfg.auth.jwt_public_key);
    if private.trim().is_empty() && public.trim().is_empty() && !cfg.is_production() {
        let pair = oxb_infra_security::generate_key_pair()
            .map_err(|e| AppRunError::component("tokens", e))?;
        let provider = oxb_infra_security::JwtProvider::new(&pair.private_b64, &pair.public_b64)
            .map_err(|e| AppRunError::component("tokens", e))?;
        return Ok(Arc::new(provider));
    }
    if public.trim().is_empty() {
        return Ok(Arc::new(MissingKeys));
    }
    let provider = oxb_infra_security::JwtProvider::new(private, public)
        .map_err(|e| AppRunError::component("tokens", e))?;
    Ok(Arc::new(provider))
}

/// A [`TokenProvider`] with no key: signs and verifies nothing.
#[derive(Debug)]
struct MissingKeys;

impl TokenProvider for MissingKeys {
    fn issue(&self, _claims: Claims, _ttl: chrono::Duration) -> Result<Token, TokenError> {
        Err(TokenError::Key("JWT_PRIVATE_KEY is not set".into()))
    }

    fn parse(&self, _token: &str, _audience: &str) -> Result<Claims, TokenError> {
        Err(TokenError::Key("JWT_PUBLIC_KEY is not set".into()))
    }
}

/// `SMTP_HOST` empty: mail is logged (dev); otherwise SMTP.
fn mailer(cfg: &Config) -> Result<Arc<dyn oxb_infra_mailer::Mailer>, AppRunError> {
    let m = &cfg.mail;
    if m.smtp_host.trim().is_empty() {
        return Ok(Arc::new(oxb_infra_mailer::LogMailer));
    }
    let smtp = oxb_infra_mailer::SmtpMailer::new(&oxb_infra_mailer::SmtpOptions {
        host: m.smtp_host.clone(),
        port: m.smtp_port,
        user: m.smtp_user.clone().unwrap_or_default(),
        password: secret(&m.smtp_password).to_owned(),
        secure: m.smtp_secure,
        from: m.from.clone(),
    })
    .map_err(|e| AppRunError::component("mailer", e))?;
    Ok(Arc::new(smtp))
}

/// The Expo push service (`EXPO_ACCESS_TOKEN`, an empty token is allowed).
fn push(cfg: &Config) -> Result<Arc<dyn oxb_infra_push::Sender>, AppRunError> {
    let sender = oxb_infra_push::ExpoSender::new(secret(&cfg.push.expo_access_token))
        .map_err(|e| AppRunError::component("push", e))?;
    Ok(Arc::new(sender))
}

/// PostHog when `POSTHOG_KEY` is set, otherwise nothing is captured.
fn analytics(cfg: &Config) -> Result<Arc<dyn oxb_infra_observability::Analytics>, AppRunError> {
    let key = secret(&cfg.observability.posthog_key);
    if key.trim().is_empty() {
        return Ok(Arc::new(oxb_infra_observability::NoopAnalytics));
    }
    let ph = oxb_infra_observability::PostHog::new(oxb_infra_observability::PostHogOptions {
        key: key.to_owned(),
        host: cfg.observability.posthog_host.clone(),
    })
    .map_err(|e| AppRunError::component("analytics", e))?;
    Ok(Arc::new(ph))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::Instant;
    use tracing::Level;

    use super::{Runtime, step};
    use crate::testutil::*;

    const DEAD_DB: (&str, &str) = (
        "DATABASE_URL",
        "postgres://postgres:pw@127.0.0.1:1/none?sslmode=disable",
    );

    #[tokio::test]
    async fn offline_builds() {
        // Unreachable database, no network: the offline build only builds.
        let rt = Runtime::offline(cfg(&[DEAD_DB])).unwrap();
        assert!(
            rt.deps.db.pool().acquire().await.is_err(),
            "the pool is lazy and Postgres is down"
        );
        rt.close(Instant::now() + Duration::from_secs(2)).await;
    }

    #[tokio::test]
    async fn build_memory_without_db() {
        // The process build on the memory drivers boots with Postgres down.
        let rt = Runtime::build(cfg(&[DEAD_DB])).await.unwrap();
        rt.deps
            .cache
            .set("k", b"v", Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(
            rt.deps.cache.get("k").await.unwrap().as_deref(),
            Some(&b"v"[..])
        );
        rt.close(Instant::now() + Duration::from_secs(2)).await;
    }

    #[tokio::test]
    async fn drivers_that_need_redis_refuse_without_a_url() {
        // The config refuses it first; the build refuses an empty URL too.
        assert!(try_cfg(&[("CACHE_DRIVER", "redis")]).is_err());
    }

    #[tokio::test]
    async fn close_reverse_order() {
        let (sub, buf) = capture(Level::DEBUG);
        let _guard = tracing::subscriber::set_default(sub);
        let rt = Runtime::offline(cfg(&[])).unwrap();
        let started = std::time::Instant::now();
        rt.close(Instant::now() + Duration::from_secs(5)).await;
        assert!(started.elapsed() < Duration::from_secs(2));
        let log = buf.text();
        let at = |name: &str| {
            log.find(&format!("component=\"{name}\""))
                .or_else(|| log.find(&format!("component={name}")))
                .unwrap_or_else(|| panic!("no step {name} in:\n{log}"))
        };
        // Reverse of the build: analytics, pubsub, cache, database.
        assert!(at("analytics") < at("pubsub"), "{log}");
        assert!(at("pubsub") < at("cache"), "{log}");
        assert!(at("cache") < at("db"), "{log}");
        // A dependency may warn while building (the S3 client does); oxb_app must not.
        assert!(!log.contains("WARN oxb_app"), "{log}");
    }

    #[tokio::test]
    async fn step_past_the_deadline_is_dropped() {
        let (sub, buf) = capture(Level::DEBUG);
        let _guard = tracing::subscriber::set_default(sub);
        let deadline = Instant::now() + Duration::from_millis(50);
        step(
            "stuck",
            deadline,
            std::future::pending::<Result<(), String>>(),
        )
        .await;
        step("fails", deadline + Duration::from_secs(5), async {
            Err("boom".to_owned())
        })
        .await;
        let log = buf.text();
        assert!(log.contains("past the shutdown deadline"), "{log}");
        assert!(
            log.contains("close failed") && log.contains("boom"),
            "{log}"
        );
    }
}
