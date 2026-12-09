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

/// The type of a perp order (FUT-3): `limit` and `market` go to the book; the conditional types
/// wait `untriggered` until the risk service fires them (FUT-7, FUT-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderType {
    Limit,
    Market,
    /// Fires a market order when the watched price reaches the stop price.
    StopMarket,
    /// Fires a limit order (its price and time in force) when the watched price reaches the stop
    /// price.
    StopLimit,
    /// Closes in profit: always a reduce-only market order (FUT-8).
    TakeProfit,
    /// Closes at a loss: always a reduce-only market order (FUT-8).
    StopLoss,
}

impl OrderType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Limit => "limit",
            Self::Market => "market",
            Self::StopMarket => "stop_market",
            Self::StopLimit => "stop_limit",
            Self::TakeProfit => "take_profit",
            Self::StopLoss => "stop_loss",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "limit" => Some(Self::Limit),
            "market" => Some(Self::Market),
            "stop_market" => Some(Self::StopMarket),
            "stop_limit" => Some(Self::StopLimit),
            "take_profit" => Some(Self::TakeProfit),
            "stop_loss" => Some(Self::StopLoss),
            _ => None,
        }
    }

    /// Held by the risk service until a tick fires it (FUT-6).
    pub fn is_conditional(self) -> bool {
        !matches!(self, Self::Limit | Self::Market)
    }

    /// Take-profit or stop-loss: reduce-only, one of each per group (FUT-8).
    pub fn is_tp_sl(self) -> bool {
        matches!(self, Self::TakeProfit | Self::StopLoss)
    }

    /// Fires as a limit order rather than a market order.
    pub fn fires_limit(self) -> bool {
        self == Self::StopLimit
    }

    /// True when a conditional order of this type on `side` fires at `price` against `stop`
    /// (FUT-7): stop buys and stop-loss buys at or above, their sells at or below; take-profit
    /// sells at or above, buys at or below. Never for `limit` / `market`.
    pub fn fires(self, side: Side, price: u64, stop: u64) -> bool {
        match (self, side) {
            (Self::StopMarket | Self::StopLimit | Self::StopLoss, Side::Buy)
            | (Self::TakeProfit, Side::Sell) => price >= stop,
            (Self::StopMarket | Self::StopLimit | Self::StopLoss, Side::Sell)
            | (Self::TakeProfit, Side::Buy) => price <= stop,
            (Self::Limit | Self::Market, _) => false,
        }
    }
}

/// The price a conditional order watches (FUT-3): the mark (RSK-1) or the last trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingType {
    Mark,
    Last,
}

impl WorkingType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mark => "mark",
            Self::Last => "last",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "mark" => Some(Self::Mark),
            "last" => Some(Self::Last),
            _ => None,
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

/// An order's state (SPT-12): `untriggered` while a conditional order waits for its tick
/// (FUT-18), `pending` until the engine answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus {
    Untriggered,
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
            Self::Untriggered => "untriggered",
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
            "untriggered" => Self::Untriggered,
            "new" => Self::New,
            "partially_filled" => Self::PartiallyFilled,
            "filled" => Self::Filled,
            "canceled" => Self::Canceled,
            "expired" => Self::Expired,
            "rejected" => Self::Rejected,
            _ => Self::Pending,
        }
    }

    /// Still on the book, on its way there or waiting for its trigger.
    pub fn is_open(self) -> bool {
        matches!(
            self,
            Self::Untriggered | Self::Pending | Self::New | Self::PartiallyFilled
        )
    }
}

/// What a member asks for, in decimals (FUT-3, FUT-4, FUT-8, FUT-18).
#[derive(Debug, Clone, PartialEq)]
pub struct OrderRequest {
    pub side: Side,
    pub order_type: OrderType,
    pub time_in_force: Option<TimeInForce>,
    /// The limit price of a `limit` or `stop_limit` order.
    pub price: Option<Decimal>,
    /// `None` only for a `closePosition` order.
    pub quantity: Option<Decimal>,
    pub reduce_only: bool,
    /// The trigger price of a conditional order.
    pub stop_price: Option<Decimal>,
    /// The price a conditional order watches; default the mark.
    pub working_type: Option<WorkingType>,
    /// Closes the whole position at trigger (a conditional market order only, FUT-8).
    pub close_position: bool,
    /// A take-profit attached to this order, armed by its first fill (FUT-8).
    pub take_profit_price: Option<Decimal>,
    /// A stop-loss attached to this order, armed by its first fill (FUT-8).
    pub stop_loss_price: Option<Decimal>,
}

impl OrderRequest {
    /// Never increases the position: asked so, or a TP/SL, or a close-position order (FUT-8).
    pub fn is_reduce_only(&self) -> bool {
        self.reduce_only || self.close_position || self.order_type.is_tp_sl()
    }

    /// The watched price of a conditional order (default the mark), `None` for the others.
    pub fn watching(&self) -> Option<WorkingType> {
        self.order_type
            .is_conditional()
            .then(|| self.working_type.unwrap_or(WorkingType::Mark))
    }
}

/// An order that passed the filters (FUT-11, FUT-12, FUT-18): the engine's limit price and size,
/// and the time in force. The limit price is also the price its margin is held at (RSK-7): for a
/// conditional market execution, the slippage cap around the stop price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    pub ticks: u64,
    /// Zero for a `closePosition` order (sized at trigger).
    pub lots: u64,
    pub tif: TimeInForce,
    /// The stop price of a conditional order, ticks.
    pub stop_ticks: Option<u64>,
    /// The attached take-profit's stop price, ticks.
    pub take_profit_ticks: Option<u64>,
    /// The attached stop-loss's stop price, ticks.
    pub stop_loss_ticks: Option<u64>,
}

fn filter(code: &'static str, message: &str) -> AppError {
    AppError::bad_request(code, message.to_owned())
}

fn field(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

fn tick_of(market: &Market, price: Decimal) -> Result<u64, AppError> {
    market.ticks(price).ok_or_else(|| {
        filter(
            codes::INVALID_TICK,
            "price is not a multiple of the tick size",
        )
    })
}

impl OrderRequest {
    /// A stop, stop-limit, take-profit or stop-loss order names its stop price (FUT-18); checked
    /// before any price lookup.
    ///
    /// # Errors
    /// `VALIDATION_FAILED` on `body.stopPrice`.
    pub fn require_stop_price(&self) -> Result<(), AppError> {
        if self.order_type.is_conditional() && self.stop_price.is_none() {
            return Err(field(
                "body.stopPrice",
                "required for a stop, stop-limit, take-profit or stop-loss order",
            ));
        }
        Ok(())
    }

    /// The filters of FUT-11 against `market` and the price `reference` (the mark, else the last
    /// trade): a limit order on the tick and step, at least the minimum notional, within the band;
    /// a market order becomes an IOC limit at its slippage cap (FUT-12); a conditional order by
    /// FUT-18 (its stop price on the tick, a stop-limit's price within the band around the stop
    /// price, the minimum notional at the stop price).
    ///
    /// # Errors
    /// `VALIDATION_FAILED`, `INVALID_TICK`, `INVALID_LOT`, `MIN_NOTIONAL`, `PRICE_BAND`,
    /// `NO_MARK_PRICE` (a market order with no reference).
    pub fn check(&self, market: &Market, reference: Option<Decimal>) -> Result<Checked, AppError> {
        self.require_stop_price()?;
        let conditional = self.order_type.is_conditional();
        if !conditional
            && (self.stop_price.is_some() || self.working_type.is_some() || self.close_position)
        {
            return Err(field(
                "body.stopPrice",
                "a limit or market order takes no stop price, working type nor closePosition",
            ));
        }
        if self.close_position
            && !matches!(
                self.order_type,
                OrderType::StopMarket | OrderType::TakeProfit | OrderType::StopLoss
            )
        {
            return Err(field(
                "body.closePosition",
                "a conditional market order only",
            ));
        }
        let attached = self.take_profit_price.is_some() || self.stop_loss_price.is_some();
        if attached && (self.order_type.is_tp_sl() || self.close_position) {
            return Err(field(
                "body.takeProfitPrice",
                "a take-profit, stop-loss or closePosition order takes no attached TP/SL",
            ));
        }
        let lots = match (self.quantity, self.close_position) {
            (Some(_), true) => {
                return Err(field(
                    "body.quantity",
                    "a closePosition order takes no quantity",
                ));
            }
            (None, true) => 0,
            (None, false) => return Err(field("body.quantity", "required")),
            (Some(q), false) => market.lots(q).ok_or_else(|| {
                filter(
                    codes::INVALID_LOT,
                    "quantity is not a positive multiple of the step size",
                )
            })?,
        };
        let quantity = self.quantity.unwrap_or_default();
        let take_profit_ticks = self
            .take_profit_price
            .map(|p| tick_of(market, p))
            .transpose()?;
        let stop_loss_ticks = self
            .stop_loss_price
            .map(|p| tick_of(market, p))
            .transpose()?;
        let mut checked = match self.order_type {
            OrderType::Limit | OrderType::StopLimit => {
                let price = self
                    .price
                    .ok_or_else(|| field("body.price", "required for a limit order"))?;
                let ticks = tick_of(market, price)?;
                if price.saturating_mul(quantity) < market.min_notional {
                    return Err(filter(
                        codes::MIN_NOTIONAL,
                        "price × quantity is below the minimum notional",
                    ));
                }
                let band_reference = match self.order_type {
                    OrderType::StopLimit => self.stop_price,
                    _ => reference,
                };
                if !market.in_band(price, band_reference) {
                    return Err(filter(
                        codes::PRICE_BAND,
                        "price is outside the band around the mark price",
                    ));
                }
                Checked {
                    ticks,
                    lots,
                    tif: self.time_in_force.unwrap_or(TimeInForce::Gtc),
                    stop_ticks: None,
                    take_profit_ticks,
                    stop_loss_ticks,
                }
            }
            OrderType::Market
            | OrderType::StopMarket
            | OrderType::TakeProfit
            | OrderType::StopLoss => {
                if self.price.is_some() || self.time_in_force.is_some() {
                    return Err(field(
                        "body.price",
                        "a market order takes no price nor time in force",
                    ));
                }
                let reference = if conditional {
                    self.stop_price
                } else {
                    reference
                };
                let reference = reference.ok_or_else(|| {
                    AppError::conflict(
                        codes::NO_MARK_PRICE,
                        "no mark or last price yet: place a limit order",
                    )
                })?;
                if !self.close_position && reference.saturating_mul(quantity) < market.min_notional
                {
                    return Err(filter(
                        codes::MIN_NOTIONAL,
                        "quantity × mark price is below the minimum notional",
                    ));
                }
                let ticks = market
                    .market_cap(self.side, reference)
                    .ok_or_else(|| filter(codes::INVALID_LOT, "the order size is too large"))?;
                Checked {
                    ticks,
                    lots,
                    tif: TimeInForce::Ioc,
                    stop_ticks: None,
                    take_profit_ticks,
                    stop_loss_ticks,
                }
            }
        };
        if conditional {
            let stop = self.stop_price.ok_or_else(|| {
                field(
                    "body.stopPrice",
                    "required for a stop, take-profit or stop-loss order",
                )
            })?;
            checked.stop_ticks = Some(tick_of(market, stop)?);
        }
        Ok(checked)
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
