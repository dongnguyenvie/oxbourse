//! A member order: the checks before the engine and the worst-case hold (SPT-3, SPT-11), and its
//! state from the engine events (SPT-7, SPT-12).

use super::errors::{field, filter};
use oxb_kernel_core::AppError;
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
    use std::str::FromStr;

    use super::*;
    use crate::domain::engine::{Asset, Fill};
    use crate::domain::market::MarketStatus;
    use uuid::Uuid;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    /// 8 and 6 decimals, tick 0.01, step 0.0001, minimum 5, a 10 % band around 100.
    fn market() -> Market {
        Market {
            symbol: "BTCUSDT".into(),
            base_asset_id: Uuid::nil(),
            quote_asset_id: Uuid::nil(),
            base_scale: 8,
            quote_scale: 6,
            tick_size: d("0.01"),
            step_size: d("0.0001"),
            min_notional: d("5"),
            price_band_bps: 1_000,
            maker_fee_bps: 10,
            taker_fee_bps: 20,
            market_max_slippage_bps: 500,
            status: MarketStatus::Trading,
            last_price: Some(d("100")),
        }
    }

    fn request(side: Side, order_type: OrderType) -> OrderRequest {
        OrderRequest {
            side,
            order_type,
            time_in_force: None,
            price: None,
            quantity: None,
            quote_quantity: None,
        }
    }

    fn limit(side: Side, price: &str, quantity: &str) -> OrderRequest {
        OrderRequest {
            price: Some(d(price)),
            quantity: Some(d(quantity)),
            ..request(side, OrderType::Limit)
        }
    }

    fn check(r: &OrderRequest, m: &Market) -> Result<Checked, &'static str> {
        r.check(m, &m.spec().unwrap()).map_err(|e| e.code())
    }

    #[test]
    fn a_limit_order_passes_the_filters_and_holds_its_worst_case() {
        let m = market();
        // SPT-11: a buy holds price x quantity of the quote, a sell its base
        let buy = check(&limit(Side::Buy, "100", "0.5"), &m).unwrap();
        assert_eq!(
            buy,
            Checked {
                kind: OrderKind::Limit {
                    ticks: 10_000,
                    lots: 5_000,
                    tif: TimeInForce::Gtc
                },
                hold_asset: HoldAsset::Quote,
                hold_amount: 50_000_000,
            }
        );
        let sell = check(&limit(Side::Sell, "100", "0.5"), &m).unwrap();
        assert_eq!(
            (sell.hold_asset, sell.hold_amount),
            (HoldAsset::Base, 50_000_000)
        );
        // SPT-3: each filter has its code
        for (price, quantity, code) in [
            ("100.001", "1", codes::INVALID_TICK),
            ("100", "0.00001", codes::INVALID_LOT),
            ("100", "0.0499", codes::MIN_NOTIONAL),
            ("110.01", "1", codes::PRICE_BAND),
            ("89.99", "1", codes::PRICE_BAND),
        ] {
            assert_eq!(
                check(&limit(Side::Buy, price, quantity), &m),
                Err(code),
                "{price} x {quantity}"
            );
        }
        // a limit order needs both and takes no quote quantity
        let mut r = limit(Side::Buy, "100", "1");
        r.quote_quantity = Some(d("10"));
        assert_eq!(check(&r, &m), Err(codes::VALIDATION_FAILED));
        let mut r = limit(Side::Buy, "100", "1");
        r.price = None;
        assert_eq!(check(&r, &m), Err(codes::VALIDATION_FAILED));
        let mut r = limit(Side::Buy, "100", "1");
        r.quantity = None;
        assert_eq!(check(&r, &m), Err(codes::VALIDATION_FAILED));
    }

    #[test]
    fn a_market_order_is_sized_by_quantity_or_by_quote() {
        let m = market();
        let market_order = |side, quantity: Option<&str>, quote: Option<&str>| OrderRequest {
            quantity: quantity.map(d),
            quote_quantity: quote.map(d),
            ..request(side, OrderType::Market)
        };
        // by quote: a buy holds what it may spend
        let r = check(&market_order(Side::Buy, None, Some("20")), &m).unwrap();
        assert_eq!(r.kind, OrderKind::MarketQuote { minor: 20_000_000 });
        assert_eq!(r.hold_amount, 20_000_000);
        // by quantity: a sell holds the base
        let r = check(&market_order(Side::Sell, Some("0.2"), None), &m).unwrap();
        assert_eq!(r.kind, OrderKind::MarketBase { lots: 2_000 });
        assert_eq!(r.hold_amount, 20_000_000);
        // SPT-11: a buy by quantity is an IOC limit at the cap, held at that price
        let r = check(&market_order(Side::Buy, Some("1"), None), &m).unwrap();
        assert_eq!(
            r.kind,
            OrderKind::Limit {
                ticks: 11_550,
                lots: 10_000,
                tif: TimeInForce::Ioc
            }
        );
        assert_eq!(r.hold_amount, 115_500_000);
        let mut fresh = market();
        fresh.last_price = None;
        assert_eq!(
            check(&market_order(Side::Buy, Some("1"), None), &fresh),
            Err(codes::PRICE_BAND),
            "no last price to cap at"
        );
        for (side, quantity, quote, code) in [
            (Side::Buy, None, None, codes::VALIDATION_FAILED),
            (Side::Buy, Some("1"), Some("10"), codes::VALIDATION_FAILED),
            (Side::Sell, None, Some("10"), codes::VALIDATION_FAILED),
            (Side::Buy, None, Some("4.99"), codes::MIN_NOTIONAL),
            (Side::Buy, None, Some("10.0000001"), codes::INVALID_LOT),
            (Side::Sell, Some("0.04"), None, codes::MIN_NOTIONAL),
            (Side::Sell, Some("0.00001"), None, codes::INVALID_LOT),
        ] {
            assert_eq!(
                check(&market_order(side, quantity, quote), &m),
                Err(code),
                "{side:?} {quantity:?} {quote:?}"
            );
        }
        let mut priced = market_order(Side::Sell, Some("1"), None);
        priced.price = Some(d("100"));
        assert_eq!(check(&priced, &m), Err(codes::VALIDATION_FAILED));
    }

    #[test]
    fn the_place_result_follows_the_events_of_its_order() {
        // SPT-7, SPT-12
        let fill = |taker_order, lots, quote| {
            EngineEvent::Fill(Fill {
                maker_order: 1,
                maker_member: Uuid::nil(),
                taker_order,
                taker_member: Uuid::nil(),
                taker_side: Side::Buy,
                ticks: 100,
                lots,
                quote,
                maker_fee: (Asset::Quote, 0),
                taker_fee: (Asset::Base, 0),
            })
        };
        let accepted = EngineEvent::Accepted { order: 7 };
        let status = |events: &[EngineEvent]| place_result(7, events).status;
        assert_eq!(status(&[]), OrderStatus::Pending);
        assert_eq!(status(&[accepted]), OrderStatus::New);
        assert_eq!(
            status(&[accepted, EngineEvent::Rested { order: 7 }]),
            OrderStatus::New
        );
        let part = place_result(
            7,
            &[
                accepted,
                fill(7, 2, 200),
                fill(7, 3, 300),
                fill(8, 9, 900),
                EngineEvent::Rested { order: 7 },
            ],
        );
        assert_eq!(part.status, OrderStatus::PartiallyFilled);
        assert_eq!((part.filled, part.quote), (5, 500), "another order's fill");
        assert_eq!(
            status(&[accepted, fill(7, 5, 500), EngineEvent::Done { order: 7 }]),
            OrderStatus::Filled
        );
        let expired = EngineEvent::Cancelled {
            order: 7,
            member: Uuid::nil(),
            status: OrderStatus::Expired,
        };
        assert_eq!(status(&[accepted, expired]), OrderStatus::Expired);
        let rejected = place_result(
            7,
            &[EngineEvent::Rejected {
                order: 7,
                reason: "expired",
            }],
        );
        assert_eq!(rejected.status, OrderStatus::Rejected);
        assert_eq!(rejected.reject_reason, Some("expired"));
    }
}
