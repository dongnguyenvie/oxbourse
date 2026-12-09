//! The use cases of the safety module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared in [`ports`], so a use
//! case never sees sqlx.

mod auto_hide;
mod block_user;
mod evidence;
mod listeners;
pub mod ports;
mod provider;
mod publish_auto_hidden;
mod publish_blocked;
mod publish_flagged;
mod publish_reported;
mod report_user;
#[cfg(test)]
pub(crate) mod testing;

use std::sync::Arc;

use oxb_infra_events::Publisher;
use oxb_infra_ratelimit::Limiter;
use oxb_kernel_core::Clock;
use oxb_kernel_db::Db;
use oxb_kernel_http::{GuardState, Guards};

pub use ports::{
    ChatMessage, Consumers, Conversations, Export, ExportBlock, ExportReport, Members,
    ModerationRepository, Objects, ProfileText, Repository, Snapshots, SourcePhoto,
};
pub use provider::SafetyProvider;
pub use report_user::ReportUserInput;

/// The use cases of the module on their shared components.
pub struct UseCases {
    core: SafetyProvider,
    db: Db,
    clock: Arc<dyn Clock>,
    events: Arc<dyn Publisher>,
    limiter: Arc<dyn Limiter>,
    guards: Arc<Guards>,
    consumers: Consumers,
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub core: SafetyProvider,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub events: Arc<dyn Publisher>,
    pub limiter: Arc<dyn Limiter>,
    pub guards: Arc<Guards>,
    pub consumers: Consumers,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            core: c.core,
            db: c.db,
            clock: c.clock,
            events: c.events,
            limiter: c.limiter,
            guards: c.guards,
            consumers: c.consumers,
        }
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
