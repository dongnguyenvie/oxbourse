//! The identity provider: the JWKS cache and the Google token verifier (EXC-2). Every call goes to
//! a fixed provider endpoint (ENG-568: no `safeget` needed) through one client capped at 8 s.

mod jwks;
#[cfg(test)]
mod testidp;
mod verifier;

pub use verifier::Verifier;

use std::sync::LazyLock;
use std::time::Duration;

/// The bound of every provider call.
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(8);

/// Google's signing keys (what `google.golang.org/api/idtoken` reads).
pub const GOOGLE_CERTS_URL: &str = "https://www.googleapis.com/oauth2/v3/certs";
/// The issuers Google signs with (`idtoken.Validate` accepts both).
pub const GOOGLE_ISSUERS: [&str; 2] = ["accounts.google.com", "https://accounts.google.com"];

/// The provider endpoints; the defaults are the real ones, a booted-app test points them at a
/// fake IdP (RB-3.16, config `IDP_*`). The issuers of the tokens stay the real constants only
/// when no override is set: an override replaces the issuer too, so a fake IdP signs for itself.
#[derive(Debug, Clone)]
pub struct IdpEndpoints {
    pub google_certs_url: String,
}

impl Default for IdpEndpoints {
    fn default() -> Self {
        Self {
            google_certs_url: GOOGLE_CERTS_URL.to_owned(),
        }
    }
}

/// The shared provider client.
static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .build()
        .unwrap_or_default()
});

fn client() -> &'static reqwest::Client {
    &CLIENT
}

/// A provider failure (boxed into `app::IdpError` at the trait boundary).
#[derive(Debug)]
pub(crate) struct IdpError(pub String);

impl std::fmt::Display for IdpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IdpError {}

impl IdpError {
    pub(crate) fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

impl From<reqwest::Error> for IdpError {
    fn from(e: reqwest::Error) -> Self {
        Self(e.to_string())
    }
}

impl From<jsonwebtoken::errors::Error> for IdpError {
    fn from(e: jsonwebtoken::errors::Error) -> Self {
        Self(e.to_string())
    }
}
