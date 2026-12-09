//! Registration of `oxb_mod_moderation` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_moderation::{Consumers, ModerationModule};

use crate::adapters::{ModerationAdmin, ModerationReports, ModerationSafety, ModerationUsers};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(ModerationModule::new(deps, consumers(deps)))
}

/// The consumers of the module, also used by the "reports" block of the member page.
pub(crate) fn consumers(deps: &Deps) -> Consumers {
    Consumers {
        accounts: Arc::new(ModerationUsers::new(deps)),
        staff: Arc::new(ModerationAdmin::new(deps)),
        flags: Arc::new(ModerationSafety::new(deps)),
        reports: Arc::new(ModerationReports::new(deps)),
    }
}
