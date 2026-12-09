//! `oxb_mod_users` consumes the blocks of a member from the safety module (ENG-583).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_safety::SafetyProvider;
use oxb_mod_users::Blocks;

/// The block reads of the safety provider.
pub struct UsersSafety {
    safety: SafetyProvider,
}

impl UsersSafety {
    pub fn new(deps: &Deps) -> Self {
        Self {
            safety: oxb_mod_safety::provider(deps),
        }
    }
}

#[async_trait]
impl Blocks for UsersSafety {
    async fn blocked_ids(&self, user_id: &str) -> Result<Vec<String>, AppError> {
        self.safety.blocked_ids(user_id).await
    }
}
