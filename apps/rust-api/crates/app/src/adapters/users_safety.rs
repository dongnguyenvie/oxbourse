//! `rb_mod_users` consumes the blocks of a member from the safety module (ENG-583).

use async_trait::async_trait;
use rb_kernel_core::AppError;
use rb_kernel_platform::Deps;
use rb_mod_safety::SafetyProvider;
use rb_mod_users::Blocks;

/// The block reads of the safety provider.
pub struct UsersSafety {
    safety: SafetyProvider,
}

impl UsersSafety {
    pub fn new(deps: &Deps) -> Self {
        Self {
            safety: rb_mod_safety::provider(deps),
        }
    }
}

#[async_trait]
impl Blocks for UsersSafety {
    async fn blocked_ids(&self, user_id: &str) -> Result<Vec<String>, AppError> {
        self.safety.blocked_ids(user_id).await
    }
}
