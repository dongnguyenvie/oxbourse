//! The use cases of the marketdata module, one per file. [`UseCases`] holds what they share and each
//! use case is one method in its own file; the traits they need are declared in [`ports`], so a use
//! case never sees sqlx.

mod candles;
pub mod ports;
mod record;

pub use candles::{CandlesInput, CandlesOutput};
pub use ports::Repository;
pub use record::{IndexSample, TradeSample};

use std::sync::Arc;

use oxb_kernel_db::Db;

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(repo: Arc<dyn Repository>, db: Db) -> Self {
        Self { repo, db }
    }
}
