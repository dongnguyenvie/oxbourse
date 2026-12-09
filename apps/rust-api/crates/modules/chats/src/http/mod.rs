//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod conversation;
mod conversations;
mod create_chat_photo_upload;
mod create_conversation;
mod mark_conversation_read;
mod messages;
mod realtime;
mod schemas;
mod send_message;
mod set_conversation_viewing;
mod set_typing;
#[cfg(test)]
pub(crate) mod testcall;
mod unread_summary;
mod unsend_message;

pub use realtime::{ChatsRealtime, HubAnnouncer};

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(conversations::conversations))
        .routes(routes!(create_conversation::create_conversation))
        .routes(routes!(conversation::conversation))
        .routes(routes!(messages::messages))
        .routes(routes!(send_message::send_message))
        .routes(routes!(unsend_message::unsend_message))
        .routes(routes!(create_chat_photo_upload::create_chat_photo_upload))
        .routes(routes!(mark_conversation_read::mark_conversation_read))
        .routes(routes!(set_typing::set_typing))
        .routes(routes!(set_conversation_viewing::set_conversation_viewing))
        .routes(routes!(unread_summary::unread_summary))
        // gen:operations
        .with_state(cases)
}
