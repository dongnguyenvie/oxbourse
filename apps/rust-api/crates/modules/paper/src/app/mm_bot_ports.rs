//! What the bot needs of the spot and perp markets and the index, in paper's own types
//! (ENG-583): the adapter in `oxb_app` maps them to spot's and futures' use cases and the index
//! log.

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_mod_ledger_port::Uuid;
use rust_decimal::Decimal;

use super::mm_bot_quote::{Filters, QuoteSide};

/// A served spot or perp market: its symbol, what prices it and the filters a quote must respect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmMarket {
    pub symbol: String,
    /// The index the ladder is quoted around: a spot market's own symbol, a perp's underlying
    /// (PAP-12).
    pub index_symbol: String,
    pub filters: Filters,
}

/// One fill of the bot's member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmFill {
    /// Grows with every fill of a symbol: what the bot has already counted (PAP-13).
    pub id: i64,
    pub side: QuoteSide,
    /// Base quantity.
    pub quantity: Decimal,
}

/// A page of fills, newest first as the source gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmFillPage {
    pub fills: Vec<MmFill>,
    /// The cursor of the next page; `None` on the last.
    pub next: Option<String>,
}

/// One post-only limit order to place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmOrder {
    pub member_id: Uuid,
    pub symbol: String,
    pub side: QuoteSide,
    pub price: Decimal,
    pub quantity: Decimal,
    pub idempotency_key: String,
}

/// The latest index tick of a symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmTick {
    pub price: Decimal,
    /// When the index was computed, ms since the Unix epoch.
    pub at_ms: i64,
    /// Fewer sources than the quorum (MKD-2, PAP-11).
    pub degraded: bool,
}

/// The orders the bot places, cancels and reads back, as the bot's member.
#[async_trait]
pub trait MmOrders: Send + Sync {
    /// The markets the engine serves.
    async fn served_markets(&self) -> Result<Vec<MmMarket>, AppError>;

    /// Places a post-only limit order; answers its order id.
    async fn place_post_only(&self, order: MmOrder) -> Result<i64, AppError>;

    /// Cancels one order of the member on `symbol`. An order that is no longer open (filled,
    /// cancelled, unknown) is done, not an error.
    async fn cancel(&self, member_id: Uuid, symbol: &str, order_id: i64) -> Result<(), AppError>;

    /// Cancels every open order of the member on `symbol`.
    async fn cancel_all(&self, member_id: Uuid, symbol: &str) -> Result<(), AppError>;

    /// Whether any order of the member on `symbol` is still open, as far as the fills have been
    /// recorded: once it is `false`, every fill of those orders is readable (PAP-13).
    async fn has_open_orders(&self, member_id: Uuid, symbol: &str) -> Result<bool, AppError>;

    /// One page of the member's fills on `symbol`, newest first.
    async fn fills(
        &self,
        member_id: Uuid,
        symbol: &str,
        after: Option<String>,
    ) -> Result<MmFillPage, AppError>;
}

/// The latest index tick.
#[async_trait]
pub trait MmIndex: Send + Sync {
    /// `None` when the log has no tick for `symbol`.
    async fn latest(&self, symbol: &str) -> Result<Option<MmTick>, AppError>;
}
