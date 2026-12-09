//! The provider check as the use cases run it: an unconfigured provider and every verifier
//! failure are 401 `INVALID_ID_TOKEN` (Google is the only provider, EXC-2). The provider call
//! itself (JWKS) is `infra::idp`, behind [`IdentityVerifier`].

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_mod_auth_port::VerifiedIdentity;

use super::{AccountsProvider, UseCases};
use crate::domain::invalid_id_token;

/// A provider failure: logged, never shown to the client.
pub type IdpError = Box<dyn std::error::Error + Send + Sync>;

/// The provider checks.
#[async_trait]
pub trait IdentityVerifier: Send + Sync {
    /// A Google ID token whose `aud` is one of `audiences`.
    async fn google(
        &self,
        id_token: &str,
        audiences: &[String],
    ) -> Result<VerifiedIdentity, IdpError>;
}

/// What the use cases hold of the providers.
pub struct Idp {
    pub settings: IdpSettings,
    pub verifier: Arc<dyn IdentityVerifier>,
}

/// The provider ids from `config.auth`.
#[derive(Debug, Clone, Default)]
pub struct IdpSettings {
    /// `GOOGLE_CLIENT_ID_IOS`, `_ANDROID`, `_WEB`, the non-empty ones.
    pub google_client_ids: Vec<String>,
}

/// The non-empty values.
pub fn non_empty_ids<'a>(values: impl IntoIterator<Item = Option<&'a str>>) -> Vec<String> {
    values
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect()
}

impl UseCases {
    /// A Google ID token.
    pub async fn verify_google(&self, id_token: &str) -> Result<VerifiedIdentity, AppError> {
        let s = &self.idp.settings;
        if s.google_client_ids.is_empty() {
            return Err(invalid_id_token());
        }
        self.idp
            .verifier
            .google(id_token, &s.google_client_ids)
            .await
            .map_err(|e| refused("google", &e))
    }
}

/// The identity part of the accounts provider the users module consumes (identity linking,
/// ACC-20..23).
impl AccountsProvider {
    /// A Google ID token.
    pub async fn verify_google(&self, id_token: &str) -> Result<VerifiedIdentity, AppError> {
        self.cases.verify_google(id_token).await
    }
}

fn refused(provider: &str, e: &IdpError) -> AppError {
    tracing::debug!(provider, error = %e, "auth: identity token refused");
    invalid_id_token()
}

#[cfg(test)]
mod tests {
    use crate::app::IdpSettings;
    use crate::app::testing::Harness;
    use oxb_mod_auth_port::VerifiedIdentity;

    fn ident() -> VerifiedIdentity {
        VerifiedIdentity {
            subject: "s1".into(),
            email: Some("a@example.test".into()),
            email_verified: true,
            name: None,
        }
    }

    fn configured() -> IdpSettings {
        IdpSettings {
            google_client_ids: vec!["g".into()],
        }
    }

    fn invalid<T: std::fmt::Debug>(r: Result<T, oxb_kernel_core::AppError>) {
        let e = r.unwrap_err();
        assert_eq!((e.status(), e.code()), (401, "INVALID_ID_TOKEN"));
    }

    #[tokio::test]
    async fn unconfigured_or_failed() {
        let off = Harness::new();
        *off.verifier.0.lock().unwrap() = Some(ident());
        invalid(off.cases.verify_google("t").await);

        let on = Harness::with(configured());
        invalid(on.cases.verify_google("t").await); // verifier fails
        *on.verifier.0.lock().unwrap() = Some(ident());
        assert_eq!(on.cases.verify_google("t").await.unwrap().subject, "s1");
    }
}
