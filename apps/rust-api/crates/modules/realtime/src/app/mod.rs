//! The use cases of the realtime module. [`UseCases`] holds what they share (the guards, the hub
//! and its closer); each use case is one method in its own file.

pub mod catalog;
mod close_sessions;
mod on_action_taken;
mod session_check;

use std::sync::Arc;

use oxb_infra_realtime::{Closer, Hub};
use oxb_kernel_http::{GuardState, Guards};

pub use session_check::GuardsCheck;

/// The use cases of the module on their shared components.
pub struct UseCases {
    pub(crate) guards: Arc<Guards>,
    pub(crate) hub: Arc<Hub>,
    closer: Arc<dyn Closer>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(guards: Arc<Guards>, hub: Arc<Hub>, closer: Arc<dyn Closer>) -> Self {
        Self {
            guards,
            hub,
            closer,
        }
    }
}

impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
