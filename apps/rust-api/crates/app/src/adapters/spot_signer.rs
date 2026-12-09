//! `oxb_mod_spot` checks signed compat requests, and the key-only listen key calls (XAP-35),
//! through the apikeys module (XAP-7, XAP-30, ENG-583).

use std::sync::Arc;

use crate::adapters::ApikeysUsers;
use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_apikeys::SignedRequests;
use oxb_mod_spot::app::{ApiPrincipal, KeyRequest, RateClass, SignedRequest, Signer};

/// The apikeys check as the spot module's [`Signer`].
pub struct SpotSigner {
    inner: SignedRequests,
}

impl SpotSigner {
    /// The check on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            inner: SignedRequests::new(deps, Arc::new(ApikeysUsers::new(deps))),
        }
    }
}

#[async_trait]
impl Signer for SpotSigner {
    async fn verify(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError> {
        self.inner.verify(req).await
    }

    async fn verify_key(&self, req: &KeyRequest) -> Result<ApiPrincipal, AppError> {
        self.inner.verify_key(req).await
    }

    async fn limit(
        &self,
        member_id: uuid::Uuid,
        client_ip: &str,
        class: RateClass,
    ) -> Result<(), AppError> {
        self.inner.limit(member_id, client_ip, class).await
    }
}
