//! The settings of the bot (PAP-10, PAP-11), read from `MM_*` variables. The bot is paper / demo
//! only: it runs when `MM_ENABLED=true`, and never in production unless `MM_ALLOW_PRODUCTION=true`
//! says so too.

use std::path::PathBuf;
use std::time::Duration;

use rust_decimal::Decimal;
use uuid::Uuid;

use super::quote::Params;

/// The kill file when `MM_KILL_FILE` is not set.
pub const DEFAULT_KILL_FILE: &str = "/tmp/oxb-mm-bot.kill";

/// Why the settings are refused.
#[derive(Debug, thiserror::Error)]
#[error("mm-bot config: {0}")]
pub struct ConfigError(pub String);

/// The bot's settings.
#[derive(Debug, Clone)]
pub struct MmConfig {
    /// `MM_ENABLED`: off by default.
    pub enabled: bool,
    /// The `system:mm` member the orders belong to (`MM_MEMBER_ID`).
    pub member_id: Uuid,
    /// `MM_SYMBOLS`: the markets to quote, comma separated.
    pub symbols: Vec<String>,
    /// The ladder (`MM_SPREAD_BPS`, `MM_LEVEL_STEP_BPS`, `MM_LEVELS`, `MM_SIZE`,
    /// `MM_MAX_INVENTORY`, `MM_SKEW_BPS`).
    pub params: Params,
    /// `MM_REFRESH_MS`: the pace of the loop.
    pub refresh: Duration,
    /// `MM_REQUOTE_BPS`: the least index move that replaces the ladder.
    pub requote_bps: u32,
    /// `MM_MAX_AGE_MS`: the ladder is replaced after this even without an index move.
    pub max_age: Duration,
    /// `MM_MAX_ORDERS_PER_SEC`: the order rate limit (PAP-11).
    pub max_orders_per_sec: u32,
    /// `MM_INDEX_STALE_MS`: an index tick older than this stops the quoting (MKD-2).
    pub index_stale_ms: i64,
    /// `MM_KILL_FILE`: the kill switch; the bot cancels everything and stays out while the file
    /// exists (XAD-22 writes and removes it).
    pub kill_file: PathBuf,
}

impl MmConfig {
    /// Reads the settings with `get`; `app_env` is the process's `APP_ENV`.
    pub fn from_lookup(
        get: impl Fn(&str) -> Option<String>,
        app_env: &str,
    ) -> Result<Self, ConfigError> {
        let flag = |k: &str| get(k).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
        let num = |k: &str, d: &str| -> Result<String, ConfigError> {
            Ok(get(k).unwrap_or_else(|| d.to_owned()))
        };
        fn parse<T: std::str::FromStr>(k: &str, v: &str) -> Result<T, ConfigError> {
            v.trim()
                .parse()
                .map_err(|_| ConfigError(format!("{k}: `{v}` is not valid")))
        }
        let enabled = flag("MM_ENABLED");
        if enabled && app_env.eq_ignore_ascii_case("production") && !flag("MM_ALLOW_PRODUCTION") {
            return Err(ConfigError(
                "MM_ENABLED in production needs MM_ALLOW_PRODUCTION=true".into(),
            ));
        }
        let member_id = match get("MM_MEMBER_ID") {
            Some(v) => parse("MM_MEMBER_ID", &v)?,
            None if enabled => return Err(ConfigError("MM_MEMBER_ID is required".into())),
            None => Uuid::nil(),
        };
        let symbols: Vec<String> = get("MM_SYMBOLS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
        if enabled && symbols.is_empty() {
            return Err(ConfigError("MM_SYMBOLS is required".into()));
        }
        let params = Params {
            spread_bps: parse("MM_SPREAD_BPS", &num("MM_SPREAD_BPS", "10")?)?,
            level_step_bps: parse("MM_LEVEL_STEP_BPS", &num("MM_LEVEL_STEP_BPS", "5")?)?,
            levels: parse("MM_LEVELS", &num("MM_LEVELS", "5")?)?,
            size: parse::<Decimal>("MM_SIZE", &num("MM_SIZE", "0.01")?)?,
            max_inventory: parse::<Decimal>("MM_MAX_INVENTORY", &num("MM_MAX_INVENTORY", "1")?)?,
            skew_bps: parse("MM_SKEW_BPS", &num("MM_SKEW_BPS", "20")?)?,
        };
        if enabled && (params.levels == 0 || params.size <= Decimal::ZERO) {
            return Err(ConfigError("MM_LEVELS and MM_SIZE must be positive".into()));
        }
        Ok(Self {
            enabled,
            member_id,
            symbols,
            params,
            refresh: Duration::from_millis(parse("MM_REFRESH_MS", &num("MM_REFRESH_MS", "1000")?)?),
            requote_bps: parse("MM_REQUOTE_BPS", &num("MM_REQUOTE_BPS", "2")?)?,
            max_age: Duration::from_millis(parse(
                "MM_MAX_AGE_MS",
                &num("MM_MAX_AGE_MS", "30000")?,
            )?),
            max_orders_per_sec: parse(
                "MM_MAX_ORDERS_PER_SEC",
                &num("MM_MAX_ORDERS_PER_SEC", "20")?,
            )?,
            index_stale_ms: parse("MM_INDEX_STALE_MS", &num("MM_INDEX_STALE_MS", "3000")?)?,
            kill_file: PathBuf::from(num("MM_KILL_FILE", DEFAULT_KILL_FILE)?),
        })
    }

    /// The settings of the typed config, whose `MM_*` values come from `.env` under the process
    /// environment (ENG-591); the app environment is the config's `APP_ENV`.
    pub fn from_config(cfg: &oxb_kernel_config::Config) -> Result<Self, ConfigError> {
        Self::from_lookup(|k| cfg.mm_bot.get(k), &cfg.app.app_env)
    }
}
