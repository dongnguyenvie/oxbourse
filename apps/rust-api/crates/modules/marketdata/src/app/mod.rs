//! The use cases of the marketdata module, one per file. [`UseCases`] holds what they share and each
//! use case is one method in its own file; the traits they need are declared in [`ports`], so a use
//! case never sees sqlx. The public books, their feeds and the index service run beside them
//! (MKD-1..5, MKD-10..13, MKD-20, MKD-25, MKD-29).

mod books;
mod candle_fold;
mod candles;
mod feed;
mod index_service;
pub mod ports;
mod record;
mod replay;
mod view;

pub use books::Books;
pub use candle_fold::{CandleFold, Units, UnitsSource};
pub use candles::{CandlesInput, CandlesOutput};
pub use feed::{DEPTH_LEVELS, FeedError, MarketBoard, Sinks, follow_board, run_feed};
pub use index_service::{IndexServiceError, run_index_service};
pub use ports::Repository;
pub use record::{IndexSample, TradeSample};
pub use view::{DepthDiff, DepthSnapshot, MarketView, PublicTrade, RECENT_TRADES, Ticker, Update};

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
