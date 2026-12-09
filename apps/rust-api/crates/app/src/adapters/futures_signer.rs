//! `oxb_mod_futures` checks signed compat requests through the apikeys module (XAP-7, XAP-30,
//! ENG-583).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_apikeys::SignedRequests;
use oxb_mod_futures::app::{ApiPrincipal, SignedRequest, Signer};

/// The apikeys check as the futures module's [`Signer`].
pub struct FuturesSigner {
    inner: SignedRequests,
}

impl FuturesSigner {
    /// The check on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            inner: SignedRequests::new(deps),
        }
    }
}

#[async_trait]
impl Signer for FuturesSigner {
    async fn verify(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError> {
        self.inner.verify(req).await
    }
}
