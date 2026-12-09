//! Value types of the book (SPT-1).

/// Engine order id, assigned by the gateway; unique per symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OrderId(pub u64);

/// Member id as the engine sees it (the member UUID as 128 bits), used for self-trade
/// prevention (SPT-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MemberId(pub u128);

/// Price in ticks of the symbol (`tickSize`, SPT-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticks(pub u64);

/// Size in lots of the symbol (`stepSize`, SPT-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Lots(pub u64);

/// Shard sequence at which the order was accepted; the time half of price-time priority (SPT-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Seq(pub u64);

/// Side of an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// A bid.
    Buy,
    /// An ask.
    Sell,
}

impl Side {
    /// The side an order of this side trades against.
    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }
}

/// An order resting on the book: what is left of it (`remaining`) at its limit price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestingOrder {
    /// The order id.
    pub id: OrderId,
    /// The member who owns the order.
    pub member: MemberId,
    /// Buy or sell.
    pub side: Side,
    /// The limit price.
    pub price: Ticks,
    /// Size not yet filled.
    pub remaining: Lots,
    /// Arrival sequence: orders at one price fill in `seq` order.
    pub seq: Seq,
}

/// Why a book call was refused; the book is unchanged after an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BookError {
    /// The id is already resting on the book.
    #[error("order {0:?} is already on the book")]
    DuplicateOrder(OrderId),
    /// The id is not resting on the book.
    #[error("order {0:?} is not on the book")]
    NotFound(OrderId),
    /// An order of size zero.
    #[error("order size must be above zero")]
    ZeroSize,
    /// A reduce larger than what is left of the order.
    #[error("reduce of {by:?} exceeds the {remaining:?} left")]
    ReduceTooLarge {
        /// The size asked to remove.
        by: Lots,
        /// The size left on the order.
        remaining: Lots,
    },
}
