//! `oxb_mod_chats` consumes the block reads of the safety module (ENG-583).

use std::collections::HashSet;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_chats::{Blocks, Gate};
use oxb_mod_safety::SafetyProvider;

/// The block reads of the safety provider.
pub struct ChatsSafety {
    safety: SafetyProvider,
}

impl ChatsSafety {
    pub fn new(deps: &Deps) -> Self {
        Self {
            safety: oxb_mod_safety::provider(deps),
        }
    }
}

#[async_trait]
impl Blocks for ChatsSafety {
    async fn blocked_among(
        &self,
        viewer_id: &str,
        ids: &[String],
    ) -> Result<HashSet<String>, AppError> {
        self.safety.blocked_among(viewer_id, ids).await
    }
}

/// CHA-123, CHA-125: the default conversation gate lets everyone talk unless one blocked the other.
#[async_trait]
impl Gate for ChatsSafety {
    async fn can_message(&self, from: &str, to: &str) -> Result<bool, AppError> {
        Ok(!self.safety.is_blocked(from, to).await?)
    }
}
