//! The HTTP layer: the one operation `realtime`, a WebSocket upgrade. `router` lists it; `oxb_app`
//! nests the result under `/v1`.

mod realtime;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};
use oxb_mod_realtime_port::Event;

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state; the 101 response is a
/// oneOf of the `events` envelopes.
pub fn router(cases: Arc<UseCases>, events: &[Event]) -> ModuleRouter {
    let mut router = OpenApiRouter::new().routes(routes!(realtime::realtime));
    realtime::document_events(router.get_openapi_mut(), events);
    router
        // gen:operations
        .with_state(cases)
}
