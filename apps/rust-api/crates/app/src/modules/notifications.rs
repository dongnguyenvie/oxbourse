//! Registration of `oxb_mod_notifications` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_notifications::{Consumers, NotificationsModule};

use crate::adapters::{
    NotificationsAdmin, NotificationsChats, NotificationsSafety, NotificationsUsers,
};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(NotificationsModule::new(deps, consumers(deps)))
}

/// The providers the notifications module consumes.
fn consumers(deps: &Deps) -> Consumers {
    let users = Arc::new(NotificationsUsers::new(deps));
    Consumers {
        members: users.clone(),
        accounts: users,
        blocks: Arc::new(NotificationsSafety::new(deps)),
        chats: Arc::new(NotificationsChats::new(deps)),
        admins: Arc::new(NotificationsAdmin::new(deps)),
    }
}
