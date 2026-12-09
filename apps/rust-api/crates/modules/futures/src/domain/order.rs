//! A member's perp order: the checks before the engine (FUT-11, FUT-12) and its state from the
//! engine events (SPT-7, SPT-12).

use oxb_kernel_core::{AppError, FieldError, codes};
use rust_decimal::Decimal;

use super::engine::EngineEvent;
use super::market::Market;

/// Buy or sell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "buy" => Some(Self::Buy),
            "sell" => Some(Self::Sell),
            _ => None,
        }
    }

    /// The other side.
    pub fn opposite(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }
}

/// `limit` or `market` (FUT-3; stop and TP/SL orders are the risk service's, FUT-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderType {
    Limit,
    Market,
}

impl OrderType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Limit => "limit",
            Self::Market => "market",
        }
    }
}

/// Time in force of a limit order (SPT-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeInForce {
    Gtc,
    Ioc,
    Fok,
    PostOnly,
}

impl TimeInForce {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gtc => "gtc",
            Self::Ioc => "ioc",
            Self::Fok => "fok",
            Self::PostOnly => "post_only",
        }
    }
}

/// An order's state (SPT-12): `pending` until the engine answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus {
    Pending,
    New,
    PartiallyFilled,
    Filled,
    Canceled,
    Expired,
    Rejected,
}

impl OrderStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::New => "new",
            Self::PartiallyFilled => "partially_filled",
            Self::Filled => "filled",
            Self::Canceled => "canceled",
            Self::Expired => "expired",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "new" => Self::New,
            "partially_filled" => Self::PartiallyFilled,
            "filled" => Self::Filled,
            "canceled" => Self::Canceled,
            "expired" => Self::Expired,
            "rejected" => Self::Rejected,
            _ => Self::Pending,
        }
    }

    /// Still on the book or on its way there.
    pub fn is_open(self) -> bool {
        matches!(self, Self::Pending | Self::New | Self::PartiallyFilled)
    }
}

/// What a member asks for, in decimals (FUT-3, FUT-4).
#[derive(Debug, Clone, PartialEq)]
pub struct OrderRequest {
    pub side: Side,
    pub order_type: OrderType,
    pub time_in_force: Option<TimeInForce>,
    pub price: Option<Decimal>,
    pub quantity: Decimal,
    pub reduce_only: bool,
}

/// An order that passed the filters (FUT-11, FUT-12): the engine's limit price and size, and the
/// time in force. The limit price is also the price its margin is held at (RSK-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    pub ticks: u64,
    pub lots: u64,
    pub tif: TimeInForce,
}

fn filter(code: &'static str, message: &str) -> AppError {
    AppError::bad_request(code, message.to_owned())
}

fn field(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

impl OrderRequest {
    /// The filters of FUT-11 against `market` and the price `reference` (the mark, else the last
    /// trade): a limit order on the tick and step, at least the minimum notional, within the band;
    /// a market order becomes an IOC limit at its slippage cap (FUT-12).
    ///
    /// # Errors
    /// `VALIDATION_FAILED`, `INVALID_TICK`, `INVALID_LOT`, `MIN_NOTIONAL`, `PRICE_BAND`,
    /// `NO_MARK_PRICE` (a market order with no reference).
    pub fn check(&self, market: &Market, reference: Option<Decimal>) -> Result<Checked, AppError> {
        let lots = market.lots(self.quantity).ok_or_else(|| {
            filter(
                codes::INVALID_LOT,
                "quantity is not a positive multiple of the step size",
            )
        })?;
        match self.order_type {
            OrderType::Limit => {
                let price = self
                    .price
                    .ok_or_else(|| field("body.price", "required for a limit order"))?;
                let ticks = market.ticks(price).ok_or_else(|| {
                    filter(
                        codes::INVALID_TICK,
                        "price is not a multiple of the tick size",
                    )
                })?;
                if price.saturating_mul(self.quantity) < market.min_notional {
                    return Err(filter(
                        codes::MIN_NOTIONAL,
                        "price × quantity is below the minimum notional",
                    ));
                }
                if !market.in_band(price, reference) {
                    return Err(filter(
                        codes::PRICE_BAND,
                        "price is outside the band around the mark price",
                    ));
                }
                Ok(Checked {
                    ticks,
                    lots,
                    tif: self.time_in_force.unwrap_or(TimeInForce::Gtc),
                })
            }
            OrderType::Market => {
                if self.price.is_some() || self.time_in_force.is_some() {
                    return Err(field(
                        "body.price",
                        "a market order takes no price nor time in force",
                    ));
                }
                let reference = reference.ok_or_else(|| {
                    AppError::conflict(
                        codes::NO_MARK_PRICE,
                        "no mark or last price yet: place a limit order",
                    )
                })?;
                if reference.saturating_mul(self.quantity) < market.min_notional {
                    return Err(filter(
                        codes::MIN_NOTIONAL,
                        "quantity × mark price is below the minimum notional",
                    ));
                }
                let ticks = market
                    .market_cap(self.side, reference)
                    .ok_or_else(|| filter(codes::INVALID_LOT, "the order size is too large"))?;
                Ok(Checked {
                    ticks,
                    lots,
                    tif: TimeInForce::Ioc,
                })
            }
        }
    }
}

/// What the engine's answer to one place command says of that order (SPT-7, SPT-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceResult {
    pub status: OrderStatus,
    pub reject_reason: Option<&'static str>,
    /// Lots filled.
    pub filled: u64,
    /// Settle minor units traded.
    pub quote: u128,
}

/// The state of order `id` after the events of its place command.
pub fn place_result(id: u64, events: &[EngineEvent]) -> PlaceResult {
    let mut r = PlaceResult {
        status: OrderStatus::Pending,
        reject_reason: None,
        filled: 0,
        quote: 0,
    };
    for e in events {
        match *e {
            EngineEvent::Accepted { order } if order == id => r.status = OrderStatus::New,
            EngineEvent::Rejected { order, reason } if order == id => {
                r.status = OrderStatus::Rejected;
                r.reject_reason = Some(reason);
            }
            EngineEvent::Fill(f) if f.taker_order == id => {
                r.filled = r.filled.saturating_add(f.lots);
                r.quote = r.quote.saturating_add(f.quote);
                r.status = OrderStatus::PartiallyFilled;
            }
            EngineEvent::Rested { order } if order == id => {
                r.status = if r.filled > 0 {
                    OrderStatus::PartiallyFilled
                } else {
                    OrderStatus::New
                };
            }
            EngineEvent::Cancelled { order, status, .. } if order == id => r.status = status,
            EngineEvent::Done { order } if order == id => r.status = OrderStatus::Filled,
            _ => {}
        }
    }
    r
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: perp order filters and place results (FUT-11, FUT-12, SPT-12)"]
    fn order_rules() {}
}
