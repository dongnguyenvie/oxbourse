//! What the apikeys operations share: the scope on the wire, the key body, the caller's member id
//! and the page size.

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_http::PageInfoBody;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::app::ApiKey;

/// Default page size.
pub use oxb_kernel_core::paging::default_first;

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
pub use oxb_kernel_core::validate::invalid;

/// The caller's member id.
pub use oxb_kernel_http::member_id;

/// The page size within 1..=100 (ENG-61).
pub use oxb_kernel_core::paging::first;
