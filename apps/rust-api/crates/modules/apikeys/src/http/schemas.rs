//! What the apikeys operations share: the scope on the wire, the key body, the caller's member id
//! and the page size.

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{MemberAuth, PageInfoBody};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::app::ApiKey;

/// Largest page size.
pub const FIRST_MAX: i64 = 100;

/// Default page size.
pub fn default_first() -> i64 {
    20
}

// `ApiKeyScope` on the wire (XAP-3): `WITHDRAW` is never granted in v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = ApiKeyScope)]
pub enum ScopeChoice {
    Read,
    Trade,
}

impl From<ScopeChoice> for ApiKeyScope {
    fn from(s: ScopeChoice) -> Self {
        match s {
            ScopeChoice::Read => ApiKeyScope::Read,
            ScopeChoice::Trade => ApiKeyScope::Trade,
        }
    }
}

impl From<ApiKeyScope> for ScopeChoice {
    fn from(s: ApiKeyScope) -> Self {
        match s {
            ApiKeyScope::Read => ScopeChoice::Read,
            ApiKeyScope::Trade => ScopeChoice::Trade,
        }
    }
}

// An API key without its secret (XAP-6).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ApiKey)]
pub struct ApiKeyBody {
    id: Uuid,
    label: String,
    /// The public key, sent as `X-OXB-APIKEY`
    api_key: String,
    #[schema(inline)]
    scopes: Vec<ScopeChoice>,
    /// Empty: any IP
    ip_allowlist: Vec<String>,
    created_at: DateTime<Utc>,
    #[schema(nullable = true)]
    last_used_at: Option<DateTime<Utc>>,
}

impl From<ApiKey> for ApiKeyBody {
    fn from(k: ApiKey) -> Self {
        Self {
            id: k.id,
            label: k.label,
            api_key: k.api_key,
            scopes: k.scopes.into_iter().map(ScopeChoice::from).collect(),
            ip_allowlist: k.ip_allowlist,
            created_at: k.created_at,
            last_used_at: k.last_used_at,
        }
    }
}

// A page of API keys (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageApiKey)]
pub struct PageApiKeyBody {
    #[schema(nullable = true)]
    pub data: Vec<ApiKeyBody>,
    pub page_info: PageInfoBody,
}

/// A 422 on one field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// The caller's member id.
pub fn member_id(auth: &MemberAuth) -> Result<Uuid, AppError> {
    auth.0
        .user_id
        .parse()
        .map_err(|_| AppError::internal("member id is not a uuid"))
}

/// A page size in 1..=100.
pub fn first(value: i64) -> Result<i64, AppError> {
    if !(1..=FIRST_MAX).contains(&value) {
        return Err(invalid("query.first", "expected number between 1 and 100"));
    }
    Ok(value)
}
