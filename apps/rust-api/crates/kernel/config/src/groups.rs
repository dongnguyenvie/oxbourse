//! One typed struct per group of variables; names and defaults are those of
//! `apps/rust-api/.env.example`.

use std::time::Duration;

use crate::{Reader, Secret};

type Sec = Option<Secret<String>>;

/// Component driver (CACHE_DRIVER, PUBSUB_DRIVER, QUEUE_DRIVER). `Postgres` is accepted by
/// QUEUE_DRIVER only (apalis-sql on the app database; the tables come from a SQL migration).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Driver {
    /// Memory.
    #[default]
    Memory,
    /// Redis.
    Redis,
    /// Postgres.
    Postgres,
}

/// DEPLOY_MODE (ENG-488).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeployMode {
    /// Single.
    #[default]
    Single,
    /// Cluster.
    Cluster,
}

/// App.
#[derive(Debug, Clone)]
pub struct App {
    /// Node env.
    pub node_env: String,
    /// APP_ENV, falling back to NODE_ENV.
    pub app_env: String,
    /// TZ: the process time zone pin; cron schedules run in UTC whatever it is (ENG-486).
    pub tz: String,
    /// Support inbox email.
    pub support_inbox_email: Option<String>,
}

/// Http.
#[derive(Debug, Clone)]
pub struct Http {
    /// Port.
    pub port: u16,
    /// Port of the internal listener that serves `GET /metrics` (ENG-40); None = not served.
    pub metrics_port: Option<u16>,
    /// Cors allowed origins.
    pub cors_allowed_origins: Vec<String>,
    /// Public web url.
    pub public_web_url: String,
    /// Public api url.
    pub public_api_url: String,
    /// Serve /docs and /openapi.* in production too.
    pub public_api_docs: bool,
    /// Reverse-proxy hops in front of the API; 0 = exposed directly.
    pub trust_proxy_hops: u32,
}

/// Db.
#[derive(Debug, Clone)]
pub struct Db {
    /// Url.
    pub url: Secret<String>,
    /// Postgres statement_timeout of every connection (ENG-575).
    pub statement_timeout: Duration,
    /// Max open conns.
    pub max_open_conns: u32,
    /// Max idle conns.
    pub max_idle_conns: u32,
    /// Conn max lifetime.
    pub conn_max_lifetime: Duration,
}

/// Redis.
#[derive(Debug, Clone)]
pub struct Redis {
    /// Required when any driver is redis.
    pub url: Sec,
    /// Key prefix.
    pub key_prefix: String,
}

/// Drivers, deploy mode and the workers switch.
#[derive(Debug, Clone)]
pub struct Drivers {
    /// Cache.
    pub cache: Driver,
    /// Pubsub.
    pub pubsub: Driver,
    /// Queue.
    pub queue: Driver,
    /// Deploy mode.
    pub deploy_mode: DeployMode,
    /// JOBS_WORKERS=on.
    pub jobs_workers: bool,
}

/// Auth.
#[derive(Debug, Clone)]
pub struct Auth {
    /// Jwt private key.
    pub jwt_private_key: Sec,
    /// Jwt public key.
    pub jwt_public_key: Sec,
    /// JWT_EXPIRES_IN_S: admin access token lifetime.
    pub admin_access_ttl: Duration,
    /// Access ttl.
    pub access_ttl: Duration,
    /// Refresh ttl.
    pub refresh_ttl: Duration,
    /// Max sessions.
    pub max_sessions: u32,
    /// Otp secret.
    pub otp_secret: Sec,
    /// Google client id ios.
    pub google_client_id_ios: Option<String>,
    /// Google client id android.
    pub google_client_id_android: Option<String>,
    /// Google client id web.
    pub google_client_id_web: Option<String>,
    /// Test seam (RB-3.16): override of the identity provider's endpoint; unset in production.
    pub idp_google_certs_url: Option<String>,
    /// AES-256-GCM key, base64 of 32 bytes.
    pub encryption_key: Sec,
    /// HMAC key of the ban list (ACC-70).
    pub ban_list_secret: Sec,
    /// Seed only; not read by the running API.
    pub admin_email: Option<String>,
    /// Admin password.
    pub admin_password: Sec,
}

/// Mail.
#[derive(Debug, Clone)]
pub struct Mail {
    /// Smtp host.
    pub smtp_host: String,
    /// Smtp port.
    pub smtp_port: u16,
    /// Smtp user.
    pub smtp_user: Option<String>,
    /// Smtp password.
    pub smtp_password: Sec,
    /// Smtp secure.
    pub smtp_secure: bool,
    /// From.
    pub from: String,
    /// Marketing from.
    pub marketing_from: String,
    /// Marketing unsubscribe secret.
    pub marketing_unsubscribe_secret: Sec,
    /// Email webhook secret.
    pub email_webhook_secret: Sec,
    /// Ses sns topic arns.
    pub ses_sns_topic_arns: Vec<String>,
}

/// Push.
#[derive(Debug, Clone)]
pub struct Push {
    /// Expo access token.
    pub expo_access_token: Sec,
}

/// Storage.
#[derive(Debug, Clone)]
pub struct Storage {
    /// Bucket.
    pub bucket: Option<String>,
    /// Access key id.
    pub access_key_id: Option<String>,
    /// Secret access key.
    pub secret_access_key: Sec,
    /// Region.
    pub region: String,
    /// Endpoint.
    pub endpoint: Option<String>,
    /// Force path style.
    pub force_path_style: bool,
    /// Key prefix.
    pub key_prefix: String,
    /// Presign ttl.
    pub presign_ttl: Duration,
    /// Public url.
    pub public_url: Option<String>,
}

/// EVENTLOG_DRIVER: the event log of the engines (EXC-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EventLogDriver {
    /// One log per process: `single` mode (the api and the engines share it).
    #[default]
    Memory,
    /// NATS JetStream at `NATS_URL`: cluster mode.
    Jetstream,
}

/// The engines (EXC-21, EXC-23, EXC-24, EXC-28, SPT-23..26).
#[derive(Debug, Clone)]
pub struct Engine {
    /// EVENTLOG_DRIVER.
    pub eventlog_driver: EventLogDriver,
    /// NATS_URL: required with EVENTLOG_DRIVER=jetstream.
    pub nats_url: Sec,
    /// ENGINE_SHARDS: `SYMBOL=shard` pairs, which spot shard owns which symbol (EXC-23).
    pub shards: std::collections::BTreeMap<String, u32>,
    /// SNAPSHOT_EVERY: a shard snapshot after each sequence that is a multiple of it (EXC-24).
    pub snapshot_every: u64,
    /// ENGINE_MAX_INFLIGHT: commands read and not yet published before a shard stops reading,
    /// and the lag at which the gateway answers `ENGINE_BUSY` (EXC-28).
    pub max_inflight: usize,
    /// SPOT_PLACE_TTL_S: a spot place command's deadline is the order's creation plus this; the
    /// engine rejects one the log stores later (SPT-14). Longer than the worst append latency.
    pub spot_place_ttl: Duration,
}

/// The market-maker bot's raw `MM_*` variables (PAP-10, ENG-591). The bot validates and types
/// them (`MmConfig`); they are kept here so a value set only in `.env` reaches it.
#[derive(Debug, Clone, Default)]
pub struct MmBot {
    vars: std::collections::BTreeMap<String, String>,
}

impl MmBot {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            vars: r.with_prefix("MM_"),
        }
    }

    /// The raw value of an `MM_*` variable.
    pub fn get(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }

    /// Settings from pairs, for tests.
    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        Self {
            vars: pairs
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        }
    }
}

/// Observability.
#[derive(Debug, Clone)]
pub struct Observability {
    /// Log level.
    pub log_level: String,
    /// `LOG_FORMAT` (`json` or `pretty`); unset follows `APP_ENV` (OBS-1).
    pub log_format: Option<String>,
    /// Otlp endpoint.
    pub otlp_endpoint: Option<String>,
    /// Service name.
    pub service_name: String,
    /// Sentry dsn.
    pub sentry_dsn: Sec,
    /// Sentry environment.
    pub sentry_environment: Option<String>,
    /// Sentry release.
    pub sentry_release: Option<String>,
    /// None = 0.1 in production, 1 elsewhere.
    pub sentry_traces_sample_rate: Option<f64>,
    /// Posthog key.
    pub posthog_key: Sec,
    /// Posthog host.
    pub posthog_host: String,
}

/// Realtime.
#[derive(Debug, Clone)]
pub struct Realtime {
    /// Open sockets per member on one process; the next one closes with 4029 (ENG-37).
    pub max_sockets_per_member: u32,
    /// Bound of a socket's send queue in frames (MKD-21).
    pub client_queue: u32,
    /// How long a send queue may stay full before the socket closes with 4008 (MKD-21).
    pub slow_after: Duration,
    /// Anonymous public-stream sockets per client IP on one process (XAP-20).
    pub anon_max_per_ip: u32,
    /// Anonymous public-stream sockets in all on one process (XAP-20).
    pub anon_max_total: u32,
}

/// The index of the `marketdata` service (MKD-1..5); its event log is the engines' (`Engine`).
#[derive(Debug, Clone)]
pub struct Market {
    /// INDEX_FEEDS: the sources the index is built from, comma separated (MKD-1); empty = every
    /// feed compiled into `oxb_infra_feeds`.
    pub index_feeds: Vec<String>,
    /// INDEX_SYMBOLS: the index symbols the feeds subscribe to, such as `BTCUSDT` (MKD-2).
    pub index_symbols: Vec<String>,
    /// INDEX_STALE_MS: oldest source price still in the index, in ms (MKD-2).
    pub index_stale_ms: i64,
    /// INDEX_OUTLIER_BPS: outlier distance from the median of the others, in bps (MKD-3).
    pub index_outlier_bps: u32,
    /// MARKET_FEED: `live` (the public exchange feeds of `INDEX_FEEDS`) or `replay` (the recorded
    /// ticks of `MARKET_REPLAY_FILE`, the offline demo, MKD-1, OSS-10).
    pub feed: MarketFeed,
    /// MARKET_REPLAY_FILE: the JSON-lines tick file of the `replay` feed.
    pub replay_file: String,
    /// MARKET_REPLAY_SPEED: the replay's pace, 1 = the recorded gaps, 10 = ten times faster, 0 =
    /// every tick at once.
    pub replay_speed: u32,
    /// MARKET_REPLAY_LOOP: play the file again when it ends (the demo keeps a live index).
    pub replay_loop: bool,
}

/// Where the index ticks come from (MARKET_FEED).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MarketFeed {
    /// The public exchange feeds.
    #[default]
    Live,
    /// A recorded tick file.
    Replay,
}

impl std::str::FromStr for MarketFeed {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "live" => Ok(Self::Live),
            "replay" => Ok(Self::Replay),
            _ => Err(()),
        }
    }
}

/// Deadlines and shutdown budget (ENG-575).
#[derive(Debug, Clone)]
pub struct Limits {
    /// Request timeout.
    pub request_timeout: Duration,
    /// Shutdown timeout.
    pub shutdown_timeout: Duration,
    /// After SIGTERM /readyz answers 503 and the process keeps serving this long.
    pub shutdown_drain: Duration,
    /// `PASSWORD_HASH_CONCURRENCY`: Argon2id runs at once per process; 0 = the CPU count (ENG-602).
    pub password_hash_concurrency: usize,
    /// `PASSWORD_HASH_MAX_WAIT_MS`: wait for a hashing slot before 503 (ENG-602).
    pub password_hash_max_wait: Duration,
}

impl App {
    pub(crate) fn read(r: &mut Reader) -> Self {
        let node_env = r.string("NODE_ENV", "development");
        Self {
            app_env: r.string("APP_ENV", &node_env),
            node_env,
            tz: r.string("TZ", "UTC"),
            support_inbox_email: r.opt("SUPPORT_INBOX_EMAIL"),
        }
    }
}

impl Http {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            port: r.parse("PORT", "7001"),
            metrics_port: r.parse_opt("METRICS_PORT"),
            cors_allowed_origins: r.list(
                "CORS_ALLOWED_ORIGINS",
                "http://localhost:3000,http://localhost:3001",
            ),
            public_web_url: r.string("PUBLIC_WEB_URL", "http://localhost:3001"),
            public_api_url: r.string("PUBLIC_API_URL", "http://localhost:7001"),
            public_api_docs: r.bool("PUBLIC_API_DOCS", false),
            trust_proxy_hops: r.parse("TRUST_PROXY_HOPS", "0"),
        }
    }
}

impl Db {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            url: Secret::new(r.string(
                "DATABASE_URL",
                "postgresql://user:password@localhost:5432/oxbourse?sslmode=disable",
            )),
            statement_timeout: r.millis("DB_STATEMENT_TIMEOUT_MS", 10_000),
            max_open_conns: r.parse("DB_MAX_OPEN_CONNS", "20"),
            max_idle_conns: r.parse("DB_MAX_IDLE_CONNS", "10"),
            conn_max_lifetime: r.seconds("DB_CONN_MAX_LIFETIME_S", 1800),
        }
    }
}

impl Redis {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            url: r.secret("REDIS_URL"),
            key_prefix: r.string("REDIS_KEY_PREFIX", "app:"),
        }
    }
}

/// Values a component driver variable accepts, with their driver.
const COMPONENT_DRIVERS: &[(&str, Driver)] =
    &[("memory", Driver::Memory), ("redis", Driver::Redis)];
const QUEUE_DRIVERS: &[(&str, Driver)] = &[
    ("memory", Driver::Memory),
    ("redis", Driver::Redis),
    ("postgres", Driver::Postgres),
];

fn driver(r: &mut Reader, name: &'static str, accepted: &[(&str, Driver)]) -> Driver {
    let value = r.string(name, "memory");
    if let Some((_, d)) = accepted.iter().find(|(k, _)| *k == value) {
        return *d;
    }
    let names: Vec<&str> = accepted.iter().map(|(k, _)| *k).collect();
    r.push(crate::ConfigError::Invalid {
        var: name,
        value,
        reason: format!("is not implemented ({})", names.join(", ")),
    });
    Driver::Memory
}

impl Drivers {
    pub(crate) fn read(r: &mut Reader) -> Self {
        let deploy_mode = match r.string("DEPLOY_MODE", "single").as_str() {
            "single" => DeployMode::Single,
            "cluster" => DeployMode::Cluster,
            other => {
                r.push(crate::ConfigError::Invalid {
                    var: "DEPLOY_MODE",
                    value: other.to_string(),
                    reason: "is not one of single, cluster".into(),
                });
                DeployMode::Single
            }
        };
        Self {
            cache: driver(r, "CACHE_DRIVER", COMPONENT_DRIVERS),
            pubsub: driver(r, "PUBSUB_DRIVER", COMPONENT_DRIVERS),
            queue: driver(r, "QUEUE_DRIVER", QUEUE_DRIVERS),
            deploy_mode,
            jobs_workers: !r.string("JOBS_WORKERS", "on").eq_ignore_ascii_case("off"),
        }
    }
}

impl Auth {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            jwt_private_key: r.secret("JWT_PRIVATE_KEY"),
            jwt_public_key: r.secret("JWT_PUBLIC_KEY"),
            admin_access_ttl: r.seconds("JWT_EXPIRES_IN_S", 86_400),
            access_ttl: r.seconds("AUTH_ACCESS_TTL_S", 900),
            refresh_ttl: r.days("AUTH_REFRESH_TTL_DAYS", 30),
            max_sessions: r.parse("AUTH_MAX_SESSIONS", "10"),
            otp_secret: r.secret("AUTH_OTP_SECRET"),
            google_client_id_ios: r.opt("GOOGLE_CLIENT_ID_IOS"),
            google_client_id_android: r.opt("GOOGLE_CLIENT_ID_ANDROID"),
            google_client_id_web: r.opt("GOOGLE_CLIENT_ID_WEB"),
            idp_google_certs_url: r.opt("IDP_GOOGLE_CERTS_URL"),
            encryption_key: r.secret("APP_ENCRYPTION_KEY"),
            ban_list_secret: r.secret("BAN_LIST_SECRET"),
            admin_email: r.opt("ADMIN_EMAIL"),
            admin_password: r.secret("ADMIN_PASSWORD"),
        }
    }
}

impl Mail {
    pub(crate) fn read(r: &mut Reader) -> Self {
        // An unset SMTP_HOST is the Mailpit host; an explicit empty one stays empty so production
        // can refuse it (the log mailer would write one-time codes to the logs).
        let smtp_host = if r.is_set("SMTP_HOST") {
            r.plain("SMTP_HOST")
        } else {
            "localhost".into()
        };
        Self {
            smtp_host,
            smtp_port: r.parse("SMTP_PORT", "1025"),
            smtp_user: r.opt("SMTP_USER"),
            smtp_password: r.secret("SMTP_PASSWORD"),
            smtp_secure: r.bool("SMTP_SECURE", false),
            from: r.string("MAIL_FROM", "Oxbourse <no-reply@oxbourse.example.com>"),
            marketing_from: r.string(
                "MARKETING_MAIL_FROM",
                "Oxbourse <hello@oxbourse.example.com>",
            ),
            marketing_unsubscribe_secret: r.secret("MARKETING_UNSUBSCRIBE_SECRET"),
            email_webhook_secret: r.secret("EMAIL_WEBHOOK_SECRET"),
            ses_sns_topic_arns: r.list("SES_SNS_TOPIC_ARNS", ""),
        }
    }
}

impl Push {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            expo_access_token: r.secret("EXPO_ACCESS_TOKEN"),
        }
    }
}

impl Storage {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            bucket: r.opt("S3_BUCKET"),
            access_key_id: r.opt("S3_ACCESS_KEY_ID"),
            secret_access_key: r.secret("S3_SECRET_ACCESS_KEY"),
            region: r.string("S3_REGION", "us-east-1"),
            endpoint: r.opt("S3_ENDPOINT"),
            force_path_style: r.bool("S3_FORCE_PATH_STYLE", false),
            key_prefix: r.plain("S3_KEY_PREFIX"),
            presign_ttl: r.seconds("S3_PRESIGN_TTL_S", 900),
            public_url: r.opt("S3_PUBLIC_URL"),
        }
    }
}

impl Engine {
    pub(crate) fn read(r: &mut Reader) -> Self {
        let eventlog_driver = match r.string("EVENTLOG_DRIVER", "memory").as_str() {
            "memory" => EventLogDriver::Memory,
            "jetstream" => EventLogDriver::Jetstream,
            other => {
                r.push(crate::ConfigError::Invalid {
                    var: "EVENTLOG_DRIVER",
                    value: other.to_string(),
                    reason: "expected memory or jetstream".into(),
                });
                EventLogDriver::Memory
            }
        };
        let raw = r.string("ENGINE_SHARDS", "BTCUSDT=0,ETHUSDT=0");
        let mut shards = std::collections::BTreeMap::new();
        for entry in raw.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            let parsed = entry.split_once('=').and_then(|(name, shard)| {
                let name = name.trim();
                let ok = !name.is_empty()
                    && name.len() <= 20
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
                let shard = shard.trim().parse::<u32>().ok()?;
                ok.then(|| (name.to_owned(), shard))
            });
            let reason = match parsed {
                None => Some(format!(
                    "`{entry}` is not SYMBOL=shard (SYMBOL: 1..=20 of A-Z, 0-9)"
                )),
                Some((name, shard)) => shards
                    .insert(name.clone(), shard)
                    .map(|_| format!("{name} is listed twice")),
            };
            if let Some(reason) = reason {
                r.push(crate::ConfigError::Invalid {
                    var: "ENGINE_SHARDS",
                    value: raw.clone(),
                    reason,
                });
            }
        }
        Self {
            eventlog_driver,
            nats_url: r.secret("NATS_URL"),
            shards,
            snapshot_every: r.parse("SNAPSHOT_EVERY", "10000"),
            max_inflight: r.parse("ENGINE_MAX_INFLIGHT", "1024"),
            spot_place_ttl: r.seconds("SPOT_PLACE_TTL_S", 30),
        }
    }
}

impl Observability {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            log_level: r.string("LOG_LEVEL", "info"),
            log_format: r.opt("LOG_FORMAT"),
            otlp_endpoint: r.opt("OTEL_EXPORTER_OTLP_ENDPOINT"),
            service_name: r.string("OTEL_SERVICE_NAME", "api"),
            sentry_dsn: r.secret("SENTRY_DSN"),
            sentry_environment: r.opt("SENTRY_ENVIRONMENT"),
            sentry_release: r.opt("SENTRY_RELEASE"),
            sentry_traces_sample_rate: r.parse_opt("SENTRY_TRACES_SAMPLE_RATE"),
            posthog_key: r.secret("POSTHOG_KEY"),
            posthog_host: r.string("POSTHOG_HOST", "https://eu.i.posthog.com"),
        }
    }
}

impl Realtime {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            max_sockets_per_member: r.parse("REALTIME_MAX_SOCKETS_PER_MEMBER", "10"),
            client_queue: r.parse("WS_CLIENT_QUEUE", "1024"),
            slow_after: r.millis("WS_SLOW_MS", 5_000),
            anon_max_per_ip: r.parse("REALTIME_ANON_MAX_PER_IP", "4"),
            anon_max_total: r.parse("REALTIME_ANON_MAX_TOTAL", "10000"),
        }
    }
}

impl Market {
    pub(crate) fn read(r: &mut Reader) -> Self {
        // Which names exist is the feeds crate's to say: the marketdata engine refuses an unknown one.
        let index_feeds = r.list("INDEX_FEEDS", "");
        Self {
            index_feeds,
            index_symbols: r.list("INDEX_SYMBOLS", "BTCUSDT,ETHUSDT"),
            index_stale_ms: r.parse("INDEX_STALE_MS", "3000"),
            index_outlier_bps: r.parse("INDEX_OUTLIER_BPS", "100"),
            feed: r.parse("MARKET_FEED", "live"),
            replay_file: r.string("MARKET_REPLAY_FILE", ""),
            replay_speed: r.parse("MARKET_REPLAY_SPEED", "1"),
            replay_loop: r.bool("MARKET_REPLAY_LOOP", true),
        }
    }
}

impl Limits {
    pub(crate) fn read(r: &mut Reader) -> Self {
        Self {
            request_timeout: r.millis("REQUEST_TIMEOUT_MS", 15_000),
            shutdown_timeout: r.millis("SHUTDOWN_TIMEOUT_MS", 15_000),
            shutdown_drain: r.millis("SHUTDOWN_DRAIN_MS", 5_000),
            password_hash_concurrency: r.parse("PASSWORD_HASH_CONCURRENCY", "0"),
            password_hash_max_wait: r.millis("PASSWORD_HASH_MAX_WAIT_MS", 2_000),
        }
    }
}
