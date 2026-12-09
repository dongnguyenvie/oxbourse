//! Framework-free types shared by the server (no axum here).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub status: String,
    pub version: String,
}

impl Health {
    pub fn ok() -> Self {
        Self {
            status: "ok".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        }
    }
}

/// Runtime config, read from env with defaults.
#[derive(Debug, Clone)]
pub struct Config {
    pub addr: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            addr: std::env::var("APP_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn health_ok() {
        assert_eq!(super::Health::ok().status, "ok");
    }
}
