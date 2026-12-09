//! `oxb_mod_wallet` reads the step-up mark of the auth module (SEC-9, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_auth::StepUpProvider;
use oxb_mod_wallet::StepUp;

/// The auth [`StepUpProvider`] as the wallet module's [`StepUp`].
pub struct WalletAuth {
    step_up: Arc<StepUpProvider>,
}

impl WalletAuth {
    /// The provider alone: no auth module is built.
    pub fn new(deps: &Deps) -> Self {
        Self {
            step_up: oxb_mod_auth::step_up_provider(deps),
        }
    }
}

#[async_trait]
impl StepUp for WalletAuth {
    async fn is_fresh(&self, user_id: &str, session_id: &str) -> Result<bool, AppError> {
        self.step_up.is_fresh(user_id, session_id).await
    }
}
