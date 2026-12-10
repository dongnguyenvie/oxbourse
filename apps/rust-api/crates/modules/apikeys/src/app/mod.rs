//! The use cases of the apikeys module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file. The member operations (XAP-6) are `create_api_key`,
//! `list_api_keys`, `revoke_api_key`; the check of a signed request (XAP-4, XAP-7) is in [`verify`];
//! the `users.deleted` / `users.purged` listeners in `listeners`.

mod create_api_key;
mod list_api_keys;
mod listeners;
mod revoke_api_key;
pub mod verify;

pub use create_api_key::{CreateApiKey, CreateApiKeyInput};
pub use list_api_keys::ListApiKeys;
pub use revoke_api_key::RevokeApiKey;

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_cache::Cache;
use oxb_infra_ratelimit::Limiter;
use oxb_infra_security::Cipher;
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db};
use oxb_kernel_http::Guards;
use uuid::Uuid;

use crate::infra::KeyRow;

/// What the module needs of the members (ENG-583): the status of the member a key belongs to, so a
/// banned, suspended or deleted member's keys stop working (ACC-72, XAP-7). `oxb_app` adapts the
/// users module to it.
#[async_trait]
pub trait Members: Send + Sync {
    /// The member's status (`ACTIVE`, `BANNED`, ...), or `None` when the member does not exist.
    async fn status(&self, conn: Conn<'_>, member_id: Uuid) -> Result<Option<String>, AppError>;
}

/// One key as the member sees it: never the secret (XAP-6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiKey {
    pub id: Uuid,
    pub label: String,
    pub api_key: String,
    pub scopes: Vec<ApiKeyScope>,
    pub ip_allowlist: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// The stored scope strings as scopes; a value no longer known is dropped (the table's check
/// admits only `READ` and `TRADE`).
pub(crate) fn scopes_of(raw: &[String]) -> Vec<ApiKeyScope> {
    ApiKeyScope::ALL
        .iter()
        .copied()
        .filter(|s| raw.iter().any(|r| r == s.as_str()))
        .collect()
}

impl From<KeyRow> for ApiKey {
    fn from(r: KeyRow) -> Self {
        Self {
            id: r.id,
            label: r.label,
            api_key: r.api_key,
            scopes: scopes_of(&r.scopes),
            ip_allowlist: r.ip_allowlist,
            created_at: r.created_at,
            last_used_at: r.last_used_at,
        }
    }
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    db: Db,
    clock: Arc<dyn Clock>,
    cipher: Arc<dyn Cipher>,
    cache: Arc<dyn Cache>,
    limiter: Arc<dyn Limiter>,
    guards: Arc<Guards>,
    members: Arc<dyn Members>,
    rate_limits: verify::RateLimits,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        cipher: Arc<dyn Cipher>,
        cache: Arc<dyn Cache>,
        limiter: Arc<dyn Limiter>,
        guards: Arc<Guards>,
        members: Arc<dyn Members>,
    ) -> Self {
        Self {
            db,
            clock,
            cipher,
            cache,
            limiter,
            guards,
            members,
            rate_limits: verify::RateLimits::default(),
        }
    }

    /// Replaces the default rate limits (XAP-4) with the configured ones.
    #[must_use]
    pub fn with_rate_limits(mut self, rate_limits: verify::RateLimits) -> Self {
        self.rate_limits = rate_limits;
        self
    }
}

impl oxb_kernel_http::GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}

/// A cipher failure: a missing or wrong `APP_ENCRYPTION_KEY` is a server fault.
pub(crate) fn crypto(e: oxb_infra_security::CryptoError) -> AppError {
    AppError::internal(e)
}

/// A cache failure (replay store, limiter).
pub(crate) fn cache(e: oxb_infra_cache::CacheError) -> AppError {
    AppError::internal(e)
}
