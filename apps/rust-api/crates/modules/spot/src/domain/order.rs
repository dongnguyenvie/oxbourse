//! A member order: the checks before the engine and the worst-case hold (SPT-3, SPT-11), and its
//! state from the engine events (SPT-7, SPT-12).

use oxb_kernel_core::{AppError, FieldError};
use rust_decimal::Decimal;

use super::engine::{EngineEvent, MarketSpec, OrderKind};
use super::market::Market;
use oxb_kernel_core::codes;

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
}

/// `limit` or `market` (SPT-2).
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

/// Time in force of a limit order (SPT-2); `post_only` is the compat `LIMIT_MAKER`.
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

/// What a member asks for, in decimals (SPT-2).
#[derive(Debug, Clone, PartialEq)]
pub struct OrderRequest {
    pub side: Side,
    pub order_type: OrderType,
    pub time_in_force: Option<TimeInForce>,
    pub price: Option<Decimal>,
    pub quantity: Option<Decimal>,
    pub quote_quantity: Option<Decimal>,
}

/// Which asset of the market a hold is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldAsset {
    Base,
    Quote,
}

/// An order that passed the filters: what the engine gets and what is held (SPT-3, SPT-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    pub kind: OrderKind,
    pub hold_asset: HoldAsset,
    /// Minor units of the hold asset, > 0.
    pub hold_amount: u128,
}

fn filter(code: &'static str, message: &str) -> AppError {
    AppError::bad_request(code, message.to_owned())
}

fn field(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

impl OrderRequest {
    /// Runs the filters of SPT-3 against `market` and sizes the worst-case hold (SPT-11).
    ///
    /// # Errors
    /// `VALIDATION_FAILED` for a field the type does not take or lacks, `INVALID_TICK`,
    /// `INVALID_LOT`, `MIN_NOTIONAL`, `PRICE_BAND`.
    pub fn check(&self, market: &Market, spec: &MarketSpec) -> Result<Checked, AppError> {
        let overflow = || filter(codes::INVALID_LOT, "the order size is too large");
        match self.order_type {
            OrderType::Limit => {
                if self.quote_quantity.is_some() {
                    return Err(field(
                        "body.quoteQuantity",
                        "a limit order takes a quantity",
                    ));
                }
                let price = self
                    .price
                    .ok_or_else(|| field("body.price", "required for a limit order"))?;
                let quantity = self
                    .quantity
                    .ok_or_else(|| field("body.quantity", "required for a limit order"))?;
                let ticks = market.ticks(price).ok_or_else(|| {
                    filter(
                        codes::INVALID_TICK,
                        "price is not a multiple of the tick size",
                    )
                })?;
                let lots = market.lots(quantity).ok_or_else(|| {
                    filter(
                        codes::INVALID_LOT,
                        "quantity is not a positive multiple of the step size",
                    )
                })?;
                if price.saturating_mul(quantity) < market.min_notional {
                    return Err(filter(
                        codes::MIN_NOTIONAL,
                        "price × quantity is below the minimum notional",
                    ));
                }
                if !market.in_band(price) {
                    return Err(filter(
                        codes::PRICE_BAND,
                        "price is outside the band around the last price",
                    ));
                }
                let (hold_asset, hold_amount) = match self.side {
                    Side::Buy => (
                        HoldAsset::Quote,
                        spec.quote_amount(ticks, lots).ok_or_else(overflow)?,
                    ),
                    Side::Sell => (
                        HoldAsset::Base,
                        spec.base_amount(lots).ok_or_else(overflow)?,
                    ),
                };
                Ok(Checked {
                    kind: OrderKind::Limit {
                        ticks,
                        lots,
                        tif: self.time_in_force.unwrap_or(TimeInForce::Gtc),
                    },
                    hold_asset,
                    hold_amount,
                })
            }
            OrderType::Market => {
                if self.price.is_some() || self.time_in_force.is_some() {
                    return Err(field(
                        "body.price",
                        "a market order takes no price nor time in force",
                    ));
                }
                match (self.quantity, self.quote_quantity, self.side) {
                    (Some(_), Some(_), _) | (None, None, _) => Err(field(
                        "body.quantity",
                        "a market order takes one of quantity and quoteQuantity",
                    )),
                    (None, Some(_), Side::Sell) => Err(field(
                        "body.quoteQuantity",
                        "quoteQuantity is for a market buy; sell by quantity",
                    )),
                    (None, Some(quote), Side::Buy) => {
                        let minor =
                            market
                                .quote_minor(quote)
                                .filter(|m| *m > 0)
                                .ok_or_else(|| {
                                    filter(
                                        codes::INVALID_LOT,
                                        "quoteQuantity has more decimals than the quote asset",
                                    )
                                })?;
                        if quote < market.min_notional {
                            return Err(filter(
                                codes::MIN_NOTIONAL,
                                "quoteQuantity is below the minimum notional",
                            ));
                        }
                        Ok(Checked {
                            kind: OrderKind::MarketQuote { minor },
                            hold_asset: HoldAsset::Quote,
                            hold_amount: minor,
                        })
                    }
                    (Some(quantity), None, side) => {
                        let lots = market.lots(quantity).ok_or_else(|| {
                            filter(
                                codes::INVALID_LOT,
                                "quantity is not a positive multiple of the step size",
                            )
                        })?;
                        if let Some(reference) = market.last_price
                            && reference.saturating_mul(quantity) < market.min_notional
                        {
                            return Err(filter(
                                codes::MIN_NOTIONAL,
                                "quantity × last price is below the minimum notional",
                            ));
                        }
                        self.market_by_quantity(market, spec, side, lots)
                    }
                }
            }
        }
    }

    /// A market order by quantity (SPT-11): a sell holds its base and goes as `MARKET`; a buy
    /// goes as a `LIMIT IOC` at the band cap ([`Market::market_buy_cap`]) and holds the quote of
    /// that price, so no fill can spend more than the hold.
    fn market_by_quantity(
        &self,
        market: &Market,
        spec: &MarketSpec,
        side: Side,
        lots: u64,
    ) -> Result<Checked, AppError> {
        let overflow = || filter(codes::INVALID_LOT, "the order size is too large");
        match side {
            Side::Sell => Ok(Checked {
                kind: OrderKind::MarketBase { lots },
                hold_asset: HoldAsset::Base,
                hold_amount: spec.base_amount(lots).ok_or_else(overflow)?,
            }),
            Side::Buy => {
                let cap = market.market_buy_cap(spec).ok_or_else(|| {
                    filter(
                        codes::PRICE_BAND,
                        "no last price yet: buy at market with quoteQuantity",
                    )
                })?;
                Ok(Checked {
                    kind: OrderKind::Limit {
                        ticks: cap,
                        lots,
                        tif: TimeInForce::Ioc,
                    },
                    hold_asset: HoldAsset::Quote,
                    hold_amount: spec.quote_amount(cap, lots).ok_or_else(overflow)?,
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
    /// Quote minor units traded.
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
    #[ignore = "test ticket: unit: order filters, holds and place results (SPT-3, SPT-11, SPT-12)"]
    fn order_rules() {}
}
