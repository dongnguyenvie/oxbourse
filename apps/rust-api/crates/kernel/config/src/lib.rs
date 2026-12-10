//! `oxb_kernel_config`: the whole environment read once into typed structs, one per group, with the
//! variable names and defaults of `apps/rust-api/.env.example` (RB-1 Design, ENG-75..78, ENG-591, ENG-405,
//! ENG-584, ENG-587, ENG-576). There is no global: `Config::load()` returns the value and the
//! caller passes it down.

#![deny(missing_docs)]
mod error;
mod groups;
mod secret;
mod validate;
mod vars;

pub use error::{ConfigError, ConfigErrors};
pub use groups::{
    App, Auth, Chain, Db, DeployMode, Driver, Drivers, Engine, EventLogDriver,
    FAUCET_LIMITS_DEFAULT, Faucet, FaucetLimit, Http, Limits, Mail, Market, MarketFeed, MmBot,
    Observability, Push, Realtime, Redis, Signer, SignerDriver, Storage,
};
pub use secret::Secret;
pub use vars::{Reader, Vars};

/// Every variable of the process, grouped.
#[derive(Debug, Clone)]
pub struct Config {
    /// App.
    pub app: App,
    /// Http.
    pub http: Http,
    /// Db.
    pub db: Db,
    /// Redis.
    pub redis: Redis,
    /// Drivers.
    pub drivers: Drivers,
    /// Auth.
    pub auth: Auth,
    /// Mail.
    pub mail: Mail,
    /// Signer.
    pub signer: Signer,
    /// Chain.
    pub chain: Chain,
    /// The demo faucet (FCT-1..3).
    pub faucet: Faucet,
    /// Push.
    pub push: Push,
    /// Storage.
    pub storage: Storage,
    /// Engines.
    pub engine: Engine,
    /// Observability.
    pub observability: Observability,
    /// Realtime.
    pub realtime: Realtime,
    /// Limits.
    pub limits: Limits,
    /// The event log and the index (EXC-21, MKD-1..5).
    pub market: Market,
    /// The market-maker bot's `MM_*` variables.
    pub mm_bot: MmBot,
}

impl Config {
    /// Reads `.env` (if present) under the process environment and checks what must hold at boot.
    pub fn load() -> Result<Self, ConfigErrors> {
        let vars = Vars::from_process().map_err(|e| ConfigErrors(vec![e]))?;
        let mut cfg = Self::from_vars(&vars)?;
        cfg.dev_otp_secret();
        Ok(cfg)
    }

    /// Outside production an unset `AUTH_OTP_SECRET` gets a random per-process value, so email
    /// OTP works in a fresh checkout; hashes do not survive a restart (ENG-604). Production
    /// refuses a missing secret in [`Config::validate`] (ENG-576).
    fn dev_otp_secret(&mut self) {
        if self.is_production() || self.auth.otp_secret.is_some() {
            return;
        }
        let mut b = [0u8; 32];
        rand::fill(&mut b[..]);
        let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
        self.auth.otp_secret = Some(Secret::new(hex));
        eprintln!(
            "WARN AUTH_OTP_SECRET is unset: using a random per-process dev value (OTPs do not survive a restart); set one with `openssl rand -hex 32`"
        );
    }

    /// Builds the config from given variables (tests, tools).
    pub fn from_vars(vars: &Vars) -> Result<Self, ConfigErrors> {
        let mut r = Reader::new(vars);
        let cfg = Self {
            app: App::read(&mut r),
            http: Http::read(&mut r),
            db: Db::read(&mut r),
            redis: Redis::read(&mut r),
            drivers: Drivers::read(&mut r),
            auth: Auth::read(&mut r),
            mail: Mail::read(&mut r),
            signer: Signer::read(&mut r),
            chain: Chain::read(&mut r),
            faucet: Faucet::read(&mut r),
            push: Push::read(&mut r),
            storage: Storage::read(&mut r),
            engine: Engine::read(&mut r),
            observability: Observability::read(&mut r),
            realtime: Realtime::read(&mut r),
            limits: Limits::read(&mut r),
            market: Market::read(&mut r),
            mm_bot: MmBot::read(&mut r),
        };
        let mut errors = r.into_errors();
        if errors.is_empty() {
            errors.extend(cfg.validate());
        }
        if errors.is_empty() {
            Ok(cfg)
        } else {
            Err(ConfigErrors(errors))
        }
    }

    /// APP_ENV=production.
    pub fn is_production(&self) -> bool {
        self.app.app_env == "production"
    }

    /// DEPLOY_MODE=cluster.
    pub fn is_cluster(&self) -> bool {
        self.drivers.deploy_mode == DeployMode::Cluster
    }

    /// Boot logs the one-replica warning: DEPLOY_MODE=single in production (ENG-584).
    pub fn warn_single_replica(&self) -> bool {
        self.drivers.deploy_mode == DeployMode::Single && self.is_production()
    }

    /// Refuses workers off with the memory queue, whatever the mode: nothing would run the jobs
    /// (ENG-584). `workers` is the process's final choice (`--worker` over JOBS_WORKERS).
    pub fn check_workers(&self, workers: bool) -> Result<(), ConfigError> {
        if !workers && self.drivers.queue == Driver::Memory {
            return Err(ConfigError::Refused {
                var: "QUEUE_DRIVER",
                reason: "is memory with workers off (--worker=false or JOBS_WORKERS=off): nothing would run the jobs; use QUEUE_DRIVER=redis and the worker binary, or run the workers here".into(),
            });
        }
        Ok(())
    }

    /// Whether any component driver is redis.
    pub fn uses_redis(&self) -> bool {
        [self.drivers.cache, self.drivers.pubsub, self.drivers.queue].contains(&Driver::Redis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../../.env.example");

    const NO_DEFAULT: [&str; 10] = [
        "NATS_URL",
        "SUPPORT_INBOX_EMAIL",
        "REDIS_URL",
        "S3_BUCKET",
        "S3_ACCESS_KEY_ID",
        "S3_SECRET_ACCESS_KEY",
        "S3_ENDPOINT",
        "S3_FORCE_PATH_STYLE",
        "S3_PUBLIC_URL",
        "S3_KEY_PREFIX",
    ];

    fn example_vars() -> Vars {
        let pairs = EXAMPLE
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| l.split_once('='))
            // Sample values for variables that have no default (an address, a bucket, a
            // placeholder prefix): the example fills them in, the code leaves them unset.
            .filter(|(k, _)| !NO_DEFAULT.contains(k))
            // `MM_*` are the bot's own raw settings (PAP-10): `MmConfig` holds their defaults.
            .filter(|(k, _)| !k.starts_with("MM_"))
            .map(|(k, v)| (k.to_owned(), v.trim_matches('"').to_owned()));
        Vars::from_pairs(pairs)
    }

    fn cfg(pairs: &[(&str, &str)]) -> Result<Config, ConfigErrors> {
        Config::from_vars(&Vars::from_pairs(pairs.iter().copied()))
    }

    fn vars_of(err: &ConfigErrors) -> Vec<&str> {
        err.0.iter().map(ConfigError::var).collect()
    }

    /// A production environment that passes every check.
    fn prod() -> Vec<(&'static str, &'static str)> {
        vec![
            ("APP_ENV", "production"),
            ("AUTH_OTP_SECRET", "s"),
            ("APP_ENCRYPTION_KEY", "s"),
            ("MARKETING_UNSUBSCRIBE_SECRET", "s"),
            ("JWT_PRIVATE_KEY", "priv"),
            ("JWT_PUBLIC_KEY", "pub"),
            ("BAN_LIST_SECRET", "s"),
            ("SMTP_HOST", "smtp.example.com"),
            ("SIGNER", "remote"),
            ("SIGNER_REMOTE_URL", "https://signer.example.com"),
            ("SIGNER_REMOTE_SECRET", "s"),
        ]
    }

    /// The variable names `groups.rs` reads: its upper-case literals with an underscore inside
    /// (`"MM_"` is a prefix, `"UTC"` a default).
    fn config_var_names() -> Vec<String> {
        include_str!("groups.rs")
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|t| {
                t.len() > 2
                    && t.contains('_')
                    && !t.ends_with('_')
                    && t.chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            })
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn env_example_lists_every_config_var() {
        // ENG-591 (OXB-14.9): `LOG_FORMAT` was read but missing from the example.
        let listed: std::collections::BTreeSet<&str> = EXAMPLE
            .lines()
            .map(|l| l.trim().trim_start_matches('#').trim())
            .filter_map(|l| l.split_once('=').map(|(k, _)| k))
            .collect();
        let names = config_var_names();
        assert!(names.len() > 50, "{names:?}");
        let missing: Vec<&String> = names
            .iter()
            .filter(|n| !listed.contains(n.as_str()))
            .collect();
        assert!(missing.is_empty(), "not in .env.example: {missing:?}");
        for n in [
            "LOG_FORMAT",
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "MM_ENABLED",
            "MARKET_FEED",
        ] {
            assert!(listed.contains(n), "{n}");
        }
    }

    /// `(file, variable)` for each `env::var("X")` outside this crate, outside tests, where `X`
    /// is a variable the typed Config reads (or an `MM_*` one).
    fn direct_reads() -> Vec<(String, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if p.is_dir() {
                    if !["tests", "examples", "benches", "target"].contains(&name.as_str()) {
                        walk(&p, out);
                    }
                } else if name.ends_with(".rs") && name != "build.rs" {
                    out.push(p);
                }
            }
        }
        let names = config_var_names();
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        walk(&crates, &mut files);
        let mut found = Vec::new();
        for f in files {
            let shown = f
                .strip_prefix(&crates)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if shown.starts_with("kernel/config/") {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            let live = text.split("#[cfg(test)]").next().unwrap_or_default();
            for part in live.split("env::var(\"").skip(1) {
                let var = part.split('"').next().unwrap_or_default();
                if var.starts_with("MM_") || names.iter().any(|n| n == var) {
                    found.push((shown.clone(), var.to_owned()));
                }
            }
        }
        found
    }

    #[test]
    fn config_vars_are_read_through_the_typed_config() {
        // OXB-14.9: `Vars::from_process` never writes the environment, so a direct
        // `std::env::var` misses a value set only in `.env` (MM_ENABLED, LOG_FORMAT, OTLP).
        let found = direct_reads();
        assert!(found.is_empty(), "read past the typed Config: {found:?}");
    }

    #[test]
    fn seed_reads_mm_member_id_through_config() {
        assert!(direct_reads().is_empty(), "{:?}", direct_reads());
    }

    #[test]
    fn dotenv_only_values_reach_log_otel_and_mm_bot() {
        let c = cfg(&[
            ("LOG_FORMAT", "pretty"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://otel:4318"),
            ("MM_ENABLED", "true"),
            ("MM_SYMBOLS", "BTCUSDT"),
            ("MMX", "no"),
        ])
        .expect("boots");
        assert_eq!(c.observability.log_format.as_deref(), Some("pretty"));
        assert_eq!(
            c.observability.otlp_endpoint.as_deref(),
            Some("http://otel:4318")
        );
        assert_eq!(c.mm_bot.get("MM_ENABLED").as_deref(), Some("true"));
        assert_eq!(c.mm_bot.get("MM_SYMBOLS").as_deref(), Some("BTCUSDT"));
        assert_eq!(c.mm_bot.get("MMX"), None);
    }

    #[test]
    fn defaults_match_env_example() {
        let mut from_example = Config::from_vars(&example_vars()).expect("the example boots");
        let from_empty = cfg(&[]).expect("an empty environment boots on defaults");
        // The one value the example sets on purpose: the dev xpub of the mock signer's deposit
        // keys (WAL-10); unset, deposit addresses are off.
        assert!(
            from_example
                .signer
                .deposit_xpub
                .as_deref()
                .is_some_and(|x| x.starts_with("xpub")),
        );
        assert_eq!(from_empty.signer.deposit_xpub, None);
        from_example.signer.deposit_xpub = None;
        assert_eq!(format!("{from_example:?}"), format!("{from_empty:?}"));
        assert_eq!(from_empty.http.port, 7001);
        assert_eq!(from_empty.db.statement_timeout.as_millis(), 10_000);
        assert_eq!(from_empty.db.max_open_conns, 20);
        assert_eq!(from_empty.drivers.queue, Driver::Memory);
        assert_eq!(from_empty.drivers.deploy_mode, DeployMode::Single);
        assert!(from_empty.drivers.jobs_workers);
        assert_eq!(from_empty.redis.key_prefix, "app:");
        assert!(!from_empty.is_production());
    }

    #[test]
    fn cluster_refuses_memory_drivers() {
        let err = cfg(&[("DEPLOY_MODE", "cluster")]).unwrap_err();
        let v = vars_of(&err);
        for var in ["CACHE_DRIVER", "PUBSUB_DRIVER", "QUEUE_DRIVER"] {
            assert!(v.contains(&var), "{var} in {v:?}");
        }
        let err = cfg(&[
            ("DEPLOY_MODE", "cluster"),
            ("EVENTLOG_DRIVER", "jetstream"),
            ("NATS_URL", "nats://localhost:4222"),
            ("CACHE_DRIVER", "redis"),
            ("PUBSUB_DRIVER", "redis"),
            ("QUEUE_DRIVER", "redis"),
        ])
        .unwrap_err();
        assert_eq!(vars_of(&err), ["REDIS_URL"]);
        let ok = cfg(&[
            ("DEPLOY_MODE", "cluster"),
            ("EVENTLOG_DRIVER", "jetstream"),
            ("NATS_URL", "nats://localhost:4222"),
            ("CACHE_DRIVER", "redis"),
            ("PUBSUB_DRIVER", "redis"),
            ("QUEUE_DRIVER", "redis"),
            ("REDIS_URL", "redis://localhost:6379/0"),
        ])
        .unwrap();
        assert!(ok.is_cluster() && ok.uses_redis());
        // a postgres queue is not redis, so a cluster refuses it too
        let err = cfg(&[
            ("DEPLOY_MODE", "cluster"),
            ("EVENTLOG_DRIVER", "jetstream"),
            ("NATS_URL", "nats://localhost:4222"),
            ("CACHE_DRIVER", "redis"),
            ("PUBSUB_DRIVER", "redis"),
            ("QUEUE_DRIVER", "postgres"),
            ("REDIS_URL", "redis://x"),
        ])
        .unwrap_err();
        assert_eq!(vars_of(&err), ["QUEUE_DRIVER"]);
        // the postgres driver is for the queue only
        assert!(cfg(&[("CACHE_DRIVER", "postgres")]).is_err());
        assert!(cfg(&[("QUEUE_DRIVER", "postgres")]).is_ok());
        assert!(cfg(&[("DEPLOY_MODE", "swarm")]).is_err());
    }

    #[test]
    fn faucet_limits() {
        let c = cfg(&[]).unwrap();
        assert!(!c.faucet.enabled);
        let usdt = c.faucet.limit("USDT").unwrap();
        assert_eq!(
            (usdt.per_request, usdt.per_day),
            (10_000_000_000, 50_000_000_000)
        );
        assert!(c.faucet.limit("BTC").is_none());
        let c = cfg(&[
            ("DEMO_FAUCET_ENABLED", "true"),
            ("FAUCET_LIMITS", " USDT=5/10 "),
        ])
        .unwrap();
        assert!(c.faucet.enabled);
        assert_eq!(c.faucet.limits.len(), 1);
        for bad in [
            "USDT=5",
            "USDT=0/10",
            "USDT=11/10",
            "usdt=1/2",
            "USDT=1/2,USDT=1/2",
            "X=-1/2",
        ] {
            let err = cfg(&[("FAUCET_LIMITS", bad)]).unwrap_err();
            assert_eq!(vars_of(&err), ["FAUCET_LIMITS"], "{bad}");
        }
    }

    #[test]
    fn workers_off_memory_queue_refused() {
        let c = cfg(&[]).unwrap();
        assert!(c.check_workers(true).is_ok());
        let e = c.check_workers(false).unwrap_err();
        assert_eq!(e.var(), "QUEUE_DRIVER");
        let c = cfg(&[("QUEUE_DRIVER", "redis"), ("REDIS_URL", "redis://x")]).unwrap();
        assert!(c.check_workers(false).is_ok());
        let c = cfg(&[("QUEUE_DRIVER", "postgres")]).unwrap();
        assert!(c.check_workers(false).is_ok());
    }

    #[test]
    fn production_refusals() {
        assert!(cfg(&prod()).is_ok());
        let c = cfg(&prod()).unwrap();
        assert!(c.is_production());
        assert!(c.warn_single_replica());

        let err = cfg(&[
            ("APP_ENV", "production"),
            ("SMTP_HOST", ""),
            ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ])
        .unwrap_err();
        let v = vars_of(&err);
        for var in [
            "AUTH_OTP_SECRET",
            "APP_ENCRYPTION_KEY",
            "MARKETING_UNSUBSCRIBE_SECRET",
            "JWT_PRIVATE_KEY",
            "JWT_PUBLIC_KEY",
            "BAN_LIST_SECRET",
            "SIGNER",
        ] {
            assert!(v.contains(&var), "{var} in {v:?}");
        }
        // SMTP_HOST defaults to localhost when empty, so it is satisfied.
        // WAL-31: production refuses the mock signer; remote needs its URL and secret.
        let mut p = prod();
        p.push(("SIGNER", "mock"));
        assert_eq!(vars_of(&cfg(&p).unwrap_err()), ["SIGNER"]);
        let mut p = prod();
        p.retain(|(k, _)| !k.starts_with("SIGNER_REMOTE"));
        assert_eq!(
            vars_of(&cfg(&p).unwrap_err()),
            ["SIGNER_REMOTE_URL", "SIGNER_REMOTE_SECRET"]
        );
        // FCT-2: production refuses the demo faucet.
        let mut p = prod();
        p.push(("DEMO_FAUCET_ENABLED", "true"));
        assert_eq!(vars_of(&cfg(&p).unwrap_err()), ["DEMO_FAUCET_ENABLED"]);
        let mut p = prod();
        p.push(("DEMO_FAUCET_ENABLED", "false"));
        assert!(cfg(&p).is_ok());
        // NODE_ENV alone selects production when APP_ENV is unset
        let mut p = prod();
        p.retain(|(k, _)| *k != "APP_ENV");
        p.push(("NODE_ENV", "production"));
        assert!(cfg(&p).unwrap().is_production());
        // development accepts missing secrets
        assert!(cfg(&[("APP_ENV", "development")]).is_ok());
    }

    #[test]
    fn auth_method_flags() {
        // ACC-197: password on, codes off by default.
        let c = cfg(&[]).unwrap();
        assert!(c.auth.password_enabled);
        assert!(!c.auth.email_code_enabled);
        // both off refuses boot, naming the variable
        let err = cfg(&[
            ("AUTH_PASSWORD_ENABLED", "false"),
            ("AUTH_EMAIL_CODE_ENABLED", "false"),
        ])
        .unwrap_err();
        assert_eq!(vars_of(&err), ["AUTH_PASSWORD_ENABLED"]);
        let c = cfg(&[
            ("AUTH_PASSWORD_ENABLED", "false"),
            ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ])
        .unwrap();
        assert!(!c.auth.password_enabled && c.auth.email_code_enabled);
        assert_eq!(
            vars_of(&cfg(&[("AUTH_EMAIL_CODE_ENABLED", "maybe")]).unwrap_err()),
            ["AUTH_EMAIL_CODE_ENABLED"]
        );
        // with codes off, production needs neither the OTP secret nor SMTP
        let mut p = prod();
        p.retain(|(k, _)| *k != "AUTH_OTP_SECRET" && *k != "SMTP_HOST");
        p.push(("SMTP_HOST", ""));
        assert!(cfg(&p).is_ok());
        p.push(("AUTH_EMAIL_CODE_ENABLED", "true"));
        assert_eq!(
            vars_of(&cfg(&p).unwrap_err()),
            ["AUTH_OTP_SECRET", "SMTP_HOST"]
        );
    }

    #[test]
    fn production_refuses_the_sample_jwt_key() {
        let sample = "LS0tLS1CRUdJTiBQVUJMSUMgS0VZLS0tLS0KTUlJQklqQU5CZ2txaGtpRzl3MEJBUUVGQUFPQ0FROEFNSUlCQ2dLQ0FRRUF0VjNyNEhVT3VwQ0RxRHVKUkFpRgo4TVRsWkVmbnJFQlZSYXZ4SEdncmRkYk4wOWthMnBCQmtreFd3ZG0wTE1CK1VRK0hISDdXZzFQL1FsVS9jQTRzCmo1WjdENlZKRllUWkFyYS9ULzhnQ2x4Vzg4dUdER25PWEVULzFodkpLbUhPVTdibnlLeDc5VlZwalQzdTFRRkYKQmdyeWdTbWZXUWROeXp0L0tEd1BBQmRUaSt5Y0ZDSGRSaGNHVENST2VOcEtzN3BaNHNFNXFmb2pEODcyeHRENAo4ampvZnQrTDN3NDFnVTlHMWFHNFFmZ0d1cnkwOFJOQUo1ZkpQcDVTYWhmU2EydU53dG42SytycEs3MThocVVMCmVoYUtGZTl4ZW5OaU1RRytCMXBjbDRKWHZkZmNWZSswaXMvOEs0ZlFpM0d3a0FOT213OHNrMFcvNllPMGdFM1UKVFFJREFRQUIKLS0tLS1FTkQgUFVCTElDIEtFWS0tLS0tCg==";
        let mut p = prod();
        p.retain(|(k, _)| *k != "JWT_PUBLIC_KEY");
        p.push(("JWT_PUBLIC_KEY", sample));
        let err = cfg(&p).unwrap_err();
        assert_eq!(vars_of(&err), ["JWT_PUBLIC_KEY"]);
    }

    #[test]
    fn runtime_limits_are_checked() {
        assert!(cfg(&[("DB_STATEMENT_TIMEOUT_MS", "20000")]).is_err());
        assert!(cfg(&[("SHUTDOWN_DRAIN_MS", "15000")]).is_err());
        assert!(cfg(&[("DB_MAX_IDLE_CONNS", "30")]).is_err());
        assert!(cfg(&[("PASSWORD_HASH_MAX_WAIT_MS", "0")]).is_err());
        assert!(cfg(&[("PASSWORD_HASH_CONCURRENCY", "-1")]).is_err());
        let c = cfg(&[("PASSWORD_HASH_CONCURRENCY", "3")]).unwrap();
        assert_eq!(c.limits.password_hash_concurrency, 3);
        assert!(cfg(&[("API_RATE_ORDER_LIMIT", "0")]).is_err());
        assert!(cfg(&[("API_RATE_OTHER_LIMIT", "0")]).is_err());
        let c = cfg(&[]).unwrap();
        assert_eq!(
            (c.limits.api_rate_order_limit, c.limits.api_rate_other_limit),
            (100, 20)
        );
        assert_eq!(
            c.limits.password_hash_max_wait,
            std::time::Duration::from_secs(2)
        );
        assert!(cfg(&[("DB_MAX_OPEN_CONNS", "0"), ("DB_MAX_IDLE_CONNS", "0")]).is_err());
        let err = cfg(&[("PORT", "abc"), ("JOBS_WORKERS", "off")]).unwrap_err();
        assert_eq!(vars_of(&err), ["PORT"], "every error names its variable");
    }

    #[test]
    fn secret_debug_redacted() {
        let s = Secret::new("hunter2".to_owned());
        assert_eq!(s.expose(), "hunter2");
        assert!(!format!("{s:?}").contains("hunter2"));
        assert!(format!("{s:?}").contains("redacted"));
        let c = cfg(&[("DATABASE_URL", "postgres://u:pw-secret@h/db")]).unwrap();
        assert!(!format!("{c:?}").contains("pw-secret"));
        assert_eq!(c.db.url.expose(), "postgres://u:pw-secret@h/db");
    }

    #[test]
    fn process_env_over_dotenv() {
        // `HOME` is in every process environment; the file sets it and another name too.
        let dir = std::env::temp_dir().join(format!("oxb-config-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(".env"),
            "HOME=from-dotenv\nRB_ONLY_IN_DOTENV=file-value\n",
        )
        .unwrap();
        let prev = std::env::current_dir().unwrap();
        std::env::set_current_dir(&dir).unwrap();
        let loaded = Vars::from_process();
        std::env::set_current_dir(prev).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        let vars = loaded.unwrap();
        let r = Reader::new(&vars);
        let home = std::env::var("HOME").unwrap();
        assert_eq!(r.plain("HOME"), home, "process env wins over .env");
        assert_eq!(
            r.plain("RB_ONLY_IN_DOTENV"),
            "file-value",
            "the file fills what is unset"
        );
    }
}
