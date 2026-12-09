//! The provider other modules consume: `oxb_app` adapts it to the trait a consumer declares
//! (ENG-583). It answers in the DTOs of `oxb_mod_appconfig_port`.

use std::sync::Arc;

use oxb_kernel_core::AppError;
use oxb_mod_appconfig_port::ConsentVersions;

use super::UseCases;

/// Gives the legal document versions a member must accept.
pub struct LegalProvider {
    cases: Arc<UseCases>,
}

impl LegalProvider {
    pub(crate) fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// The current Terms and Privacy versions (ACC-25..27).
    pub async fn consent_versions(&self) -> Result<ConsentVersions, AppError> {
        let c = self.cases.consent_versions().await?;
        Ok(ConsentVersions {
            terms: c.terms,
            privacy: c.privacy,
        })
    }
}
