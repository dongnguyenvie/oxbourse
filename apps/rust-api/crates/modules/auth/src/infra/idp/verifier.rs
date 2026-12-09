//! The Google token check (ACC-13, EXC-2).

use async_trait::async_trait;
use oxb_mod_auth_port::VerifiedIdentity;
use serde_json::Value;

use crate::app::{IdentityVerifier, IdpError as BoxError};

use super::jwks::{Claims, Jwks};
use super::{GOOGLE_ISSUERS, IdpEndpoints, IdpError};

/// The verifier over the providers' JWKS caches.
pub struct Verifier {
    google: Jwks,
}

impl Default for Verifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Verifier {
    /// The caches start empty; the first token of each provider fetches its keys.
    pub fn new() -> Self {
        Self::with_endpoints(&IdpEndpoints::default())
    }

    /// The same over other endpoints (the test seam of RB-3.16).
    pub fn with_endpoints(e: &IdpEndpoints) -> Self {
        Self {
            google: Jwks::new(e.google_certs_url.clone()),
        }
    }
}

/// A trimmed, lower-cased e-mail, `None` when absent or blank.
fn lower_email(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_lowercase())
}

/// A string claim as is.
fn string(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(str::to_owned)
}

fn claim<'a>(c: &'a Claims, k: &str) -> &'a str {
    c.get(k).and_then(Value::as_str).unwrap_or_default()
}

#[async_trait]
impl IdentityVerifier for Verifier {
    async fn google(
        &self,
        id_token: &str,
        audiences_ok: &[String],
    ) -> Result<VerifiedIdentity, BoxError> {
        let c = self
            .google
            .verify(id_token, &GOOGLE_ISSUERS, audiences_ok)
            .await?;
        let sub = claim(&c, "sub");
        if sub.is_empty() {
            return Err(boxed("google: audience or subject"));
        }
        Ok(VerifiedIdentity {
            subject: sub.to_owned(),
            email: lower_email(c.get("email")),
            email_verified: c.get("email_verified") == Some(&Value::Bool(true)),
            name: string(c.get("name")),
        })
    }
}

/// A refusal as the trait answers it.
fn boxed(msg: impl Into<String>) -> BoxError {
    Box::new(IdpError::new(msg))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use serde_json::json;

    use super::super::testidp::{FakeIdp, in_secs};
    use super::*;

    fn verifier(idp: &FakeIdp) -> Verifier {
        Verifier {
            google: Jwks::new(&idp.url),
        }
    }

    fn aud(a: &str) -> Vec<String> {
        vec![a.to_owned()]
    }

    #[tokio::test]
    async fn google_fields() {
        let idp = FakeIdp::start(&["g"]);
        let v = verifier(&idp);
        let t = idp.sign(
            "g",
            &json!({"iss": "accounts.google.com", "aud": "web", "sub": "g-1", "exp": in_secs(300),
                    "email": "  Ann@Example.COM ", "email_verified": true, "name": "Ann"}),
        );
        let id = v.google(&t, &aud("web")).await.unwrap();
        assert_eq!(id.subject, "g-1");
        assert_eq!(id.email.as_deref(), Some("ann@example.com"));
        assert!(id.email_verified);
        assert_eq!(id.name.as_deref(), Some("Ann"));

        // the https issuer is accepted too; a string email_verified is not "true"
        let t = idp.sign(
            "g",
            &json!({"iss": "https://accounts.google.com", "aud": "web", "sub": "g-2",
                    "exp": in_secs(300), "email": "b@x.io", "email_verified": "true"}),
        );
        let id = v.google(&t, &aud("web")).await.unwrap();
        assert!(!id.email_verified);

        let t = idp.sign(
            "g",
            &json!({"iss": "accounts.google.com", "aud": "web", "sub": "", "exp": in_secs(300)}),
        );
        assert!(v.google(&t, &aud("web")).await.is_err(), "empty sub");
        let t = idp.sign(
            "g",
            &json!({"iss": "accounts.google.com", "aud": "web", "exp": in_secs(300)}),
        );
        assert!(v.google(&t, &aud("web")).await.is_err(), "no sub");
    }
}
