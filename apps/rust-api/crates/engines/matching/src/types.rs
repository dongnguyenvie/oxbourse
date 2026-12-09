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
    Buy,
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
    pub id: OrderId,
    pub member: MemberId,
    pub side: Side,
    pub price: Ticks,
    pub remaining: Lots,
    pub seq: Seq,
}

/// Why a book call was refused; the book is unchanged after an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BookError {
    #[error("order {0:?} is already on the book")]
    DuplicateOrder(OrderId),
    #[error("order {0:?} is not on the book")]
    NotFound(OrderId),
    #[error("order size must be above zero")]
    ZeroSize,
    #[error("reduce of {by:?} exceeds the {remaining:?} left")]
    ReduceTooLarge { by: Lots, remaining: Lots },
}
