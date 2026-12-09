//! `oxb_mod_notifications` consumes the blocks of the safety module (ENG-583).

use std::collections::HashSet;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_notifications::Blocks;
use oxb_mod_safety::SafetyProvider;

/// The block reads of the safety provider.
pub struct NotificationsSafety {
    safety: SafetyProvider,
}

impl NotificationsSafety {
    pub fn new(deps: &Deps) -> Self {
        Self {
            safety: oxb_mod_safety::provider(deps),
        }
    }
}

#[async_trait]
impl Blocks for NotificationsSafety {
    async fn blocked_among(
        &self,
        viewer_id: &str,
        ids: &[String],
    ) -> Result<HashSet<String>, AppError> {
        self.safety.blocked_among(viewer_id, ids).await
    }
}
