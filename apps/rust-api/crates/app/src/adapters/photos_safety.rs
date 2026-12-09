//! `oxb_mod_photos` consumes the blocks of the safety module (ENG-583).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_photos::app::Blocks;
use oxb_mod_safety::SafetyProvider;

/// The block reads of the safety provider.
pub struct PhotosSafety {
    safety: SafetyProvider,
}

impl PhotosSafety {
    pub fn new(deps: &Deps) -> Self {
        Self {
            safety: oxb_mod_safety::provider(deps),
        }
    }
}

#[async_trait]
impl Blocks for PhotosSafety {
    async fn is_blocked(&self, a: &str, b: &str) -> Result<bool, AppError> {
        self.safety.is_blocked(a, b).await
    }
}
