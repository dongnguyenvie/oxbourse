//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod candles;
mod list_recent_trades;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::{Books, UseCases};

/// The module's routes and their contract, the use cases and the books applied as state.
pub fn router(cases: Arc<UseCases>, books: Arc<Books>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(candles::candles))
        // gen:operations
        .with_state(cases)
        .merge(
            OpenApiRouter::new()
                .routes(routes!(list_recent_trades::list_recent_trades))
                .with_state(books),
        )
}
