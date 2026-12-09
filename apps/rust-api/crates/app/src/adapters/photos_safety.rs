//! `rb_mod_photos` consumes the blocks of the safety module (ENG-583).

use async_trait::async_trait;
use rb_kernel_core::AppError;
use rb_kernel_platform::Deps;
use rb_mod_photos::app::Blocks;
use rb_mod_safety::SafetyProvider;

/// The block reads of the safety provider.
pub struct PhotosSafety {
    safety: SafetyProvider,
}

impl PhotosSafety {
    pub fn new(deps: &Deps) -> Self {
        Self {
            safety: rb_mod_safety::provider(deps),
        }
    }
}

#[async_trait]
impl Blocks for PhotosSafety {
    async fn is_blocked(&self, a: &str, b: &str) -> Result<bool, AppError> {
        self.safety.is_blocked(a, b).await
    }
}
