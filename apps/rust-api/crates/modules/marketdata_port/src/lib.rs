//! `oxb_mod_marketdata_port`: what other modules may use of the market-data module: the depth
//! snapshot of a book (MKD-12, MKD-13) and the ticker of a followed board (MKD-10, ENG-583). A consumer never depends on `oxb_mod_marketdata`.

#![deny(missing_docs)]

use oxb_kernel_core::AppError;

/// The engine whose book is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Book {
    /// The spot books (`evt.spot.<shard>`).
    Spot,
    /// The perp books (`evt.perp.<shard>`).
    Perp,
}

/// The top levels of one book (MKD-12): prices in ticks, sizes in lots, best first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepthSnapshot {
    /// The id of the last diff applied (`lastUpdateId`).
    pub last_update_id: u64,
    /// Bid levels `(price in ticks, qty in lots)`, best first.
    pub bids: Vec<(u64, u128)>,
    /// Ask levels `(price in ticks, qty in lots)`, best first.
    pub asks: Vec<(u64, u128)>,
}

/// Reads the depth the market-data feeds keep (MKD-13).
pub trait DepthReader: Send + Sync {
    /// The top levels of `symbol` on `book`; `None` while the feed has not seen the symbol.
    ///
    /// # Errors
    /// A symbol that is not a symbol.
    fn depth(&self, book: Book, symbol: &str) -> Result<Option<DepthSnapshot>, AppError>;
}

/// The top of one book (MKD-10): the last trade price and the best bid and ask, prices in ticks
/// and sizes in lots. The mark feed of the risk service reads it (RSK-1, RSK-8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BookTicker {
    /// Price of the last trade, ticks.
    pub last: Option<u64>,
    /// Best bid: price, lots.
    pub bid: Option<(u64, u128)>,
    /// Best ask: price, lots.
    pub ask: Option<(u64, u128)>,
}

/// Reads the ticker of the books one board follows (MKD-10).
pub trait TickerReader: Send + Sync {
    /// The ticker of `symbol`; `None` while the board has not seen the symbol, or for a symbol
    /// that is not a symbol.
    fn ticker(&self, symbol: &str) -> Option<BookTicker>;
}
