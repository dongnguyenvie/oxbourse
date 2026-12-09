//! Price-time matching of one symbol (SPT-2, SPT-4, SPT-5, SPT-6): commands in, events out.

use crate::book::OrderBook;
use crate::command::{Command, MarketAmount, NewOrder, OrderKind, TimeInForce};
use crate::event::{CancelReason, Event, RejectReason, Remaining, Trade};
use crate::spec::{Asset, Fee, SpecError, SymbolSpec, fee};
use crate::types::{Lots, MemberId, OrderId, RestingOrder, Side, Ticks};

/// What is left of the taker while it matches.
#[derive(Debug, Clone, Copy)]
enum Left {
    Lots(u64),
    Quote(u128),
}

/// Why the matching loop stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// Nothing left to trade.
    Filled,
    /// A quote-sized order has less left than one lot at the next price.
    Dust,
    /// The book is empty on the opposite side or its best price is past the limit.
    NoCross,
    /// The next maker is the taker's own member (SPT-5 `cancel-newest`).
    SelfTrade,
}

/// The matching engine of one symbol: its [`SymbolSpec`] and [`OrderBook`]. Deterministic: the
/// same commands from the same book give the same events (EXC-22).
#[derive(Debug)]
pub struct Matcher {
    spec: SymbolSpec,
    book: OrderBook,
}

impl Matcher {
    /// A matcher with an empty book.
    pub fn new(spec: SymbolSpec) -> Result<Self, SpecError> {
        Self::with_book(spec, OrderBook::new())
    }

    /// A matcher over an existing book (restored from a snapshot, EXC-24).
    pub fn with_book(spec: SymbolSpec, book: OrderBook) -> Result<Self, SpecError> {
        spec.validate()?;
        Ok(Self { spec, book })
    }

    /// The symbol's parameters.
    #[must_use]
    pub fn spec(&self) -> &SymbolSpec {
        &self.spec
    }

    /// The book, read-only (depth, snapshots).
    #[must_use]
    pub fn book(&self) -> &OrderBook {
        &self.book
    }

    /// Runs one command and appends its events to `out` (SPT-7 order, see [`Event`]).
    pub fn execute(&mut self, command: &Command, out: &mut Vec<Event>) {
        match *command {
            Command::Place(order) => self.place(order, out),
            Command::Cancel { id, member } => self.cancel(id, member, out),
            Command::CancelAll { member } => self.cancel_all(member, out),
        }
    }

    fn place(&mut self, order: NewOrder, out: &mut Vec<Event>) {
        let reject = |reason| Event::OrderRejected {
            id: order.id,
            member: order.member,
            reason,
        };
        if self.book.get(order.id).is_some() {
            out.push(reject(RejectReason::DuplicateOrder));
            return;
        }
        match order.kind {
            OrderKind::Limit { price, size, tif } => {
                if let Err(reason) = self.check_limit(&order, price, size, tif) {
                    out.push(reject(reason));
                    return;
                }
                out.push(Event::OrderAccepted(order));
                let (left, stop) = self.take(&order, price, Left::Lots(size.0), out);
                let remaining = match left {
                    Left::Lots(l) => Lots(l),
                    Left::Quote(_) => Lots(0),
                };
                match (stop, tif) {
                    (Stop::Filled, _) => out.push(done(&order)),
                    (Stop::SelfTrade, _) => out.push(cancelled(
                        &order,
                        Remaining::Lots(remaining),
                        CancelReason::SelfTrade,
                    )),
                    (_, TimeInForce::Gtc | TimeInForce::PostOnly) => {
                        self.rest(&order, price, remaining, out);
                    }
                    (_, TimeInForce::Ioc | TimeInForce::Fok) => out.push(cancelled(
                        &order,
                        Remaining::Lots(remaining),
                        CancelReason::Expired,
                    )),
                }
            }
            OrderKind::Market { amount } => {
                let cap = match self.check_market(&order, amount) {
                    Ok(cap) => cap,
                    Err(reason) => {
                        out.push(reject(reason));
                        return;
                    }
                };
                out.push(Event::OrderAccepted(order));
                let left = match amount {
                    MarketAmount::Base(size) => Left::Lots(size.0),
                    MarketAmount::Quote(q) => Left::Quote(q),
                };
                let (left, stop) = self.take(&order, cap, left, out);
                let remaining = match left {
                    Left::Lots(l) => Remaining::Lots(Lots(l)),
                    Left::Quote(q) => Remaining::Quote(q),
                };
                match stop {
                    Stop::Filled | Stop::Dust => out.push(done(&order)),
                    Stop::SelfTrade => {
                        out.push(cancelled(&order, remaining, CancelReason::SelfTrade));
                    }
                    Stop::NoCross => out.push(cancelled(&order, remaining, CancelReason::Expired)),
                }
            }
        }
    }

    /// Pre-trade checks of a limit order; the book is untouched.
    fn check_limit(
        &self,
        order: &NewOrder,
        price: Ticks,
        size: Lots,
        tif: TimeInForce,
    ) -> Result<(), RejectReason> {
        if size.0 == 0 {
            return Err(RejectReason::ZeroSize);
        }
        // SPT-2: a limit order at zero ticks is refused, so no resting order has a zero price.
        if price.0 == 0 {
            return Err(RejectReason::ZeroPrice);
        }
        if !self.amounts_fit(price, size) {
            return Err(RejectReason::Overflow);
        }
        let opposite = order.side.opposite();
        match tif {
            TimeInForce::PostOnly => {
                let takes = self
                    .book
                    .best(opposite)
                    .is_some_and(|l| crosses(order.side, price, l.price));
                if takes {
                    return Err(RejectReason::PostOnlyWouldTake);
                }
            }
            TimeInForce::Fok => {
                if !self.fok_fillable(order, price, size) {
                    return Err(RejectReason::FokUnfillable);
                }
            }
            TimeInForce::Gtc | TimeInForce::Ioc => {}
        }
        Ok(())
    }

    /// Pre-trade checks of a market order; returns its slippage-cap price (SPT-2).
    fn check_market(&self, order: &NewOrder, amount: MarketAmount) -> Result<Ticks, RejectReason> {
        let zero = match amount {
            MarketAmount::Base(size) => size.0 == 0,
            MarketAmount::Quote(q) => q == 0,
        };
        if zero {
            return Err(RejectReason::ZeroSize);
        }
        let best = self
            .book
            .best(order.side.opposite())
            .ok_or(RejectReason::NoLiquidity)?;
        let cap = self.spec.slippage_cap(order.side, best.price);
        let fits = match amount {
            MarketAmount::Base(size) => self.amounts_fit(cap, size),
            MarketAmount::Quote(q) => SymbolSpec::fee_safe(q),
        };
        if fits {
            Ok(cap)
        } else {
            Err(RejectReason::Overflow)
        }
    }

    /// True when the base and quote amounts of `size` at `price`, and their fees, fit in
    /// integers; checked once per order so every later fill of it computes exactly.
    fn amounts_fit(&self, price: Ticks, size: Lots) -> bool {
        let base = self.spec.base_amount(size);
        let quote = self.spec.quote_amount(price, size);
        matches!((base, quote), (Some(b), Some(q)) if SymbolSpec::fee_safe(b) && SymbolSpec::fee_safe(q))
    }

    /// FOK: would `size` fill in full within `price` before the first own order (SPT-4, SPT-5)?
    fn fok_fillable(&self, order: &NewOrder, price: Ticks, size: Lots) -> bool {
        let mut need = size.0;
        for maker in self.book.side_orders(order.side.opposite()) {
            if !crosses(order.side, price, maker.price) || maker.member == order.member {
                return false;
            }
            need = need.saturating_sub(maker.remaining.0);
            if need == 0 {
                return true;
            }
        }
        false
    }

    /// The matching loop: fills the taker against the front of the opposite side while it crosses
    /// `limit` (SPT-4), stopping before an own order (SPT-5). Emits `Trade` and maker `OrderDone`.
    fn take(
        &mut self,
        order: &NewOrder,
        limit: Ticks,
        mut left: Left,
        out: &mut Vec<Event>,
    ) -> (Left, Stop) {
        let opposite = order.side.opposite();
        loop {
            let fill_max = match left {
                Left::Lots(0) | Left::Quote(0) => return (left, Stop::Filled),
                Left::Lots(l) => l,
                Left::Quote(_) => u64::MAX,
            };
            let Some(maker) = self.book.front(opposite).copied() else {
                return (left, Stop::NoCross);
            };
            if !crosses(order.side, limit, maker.price) {
                return (left, Stop::NoCross);
            }
            if maker.member == order.member {
                return (left, Stop::SelfTrade);
            }
            let mut size = fill_max.min(maker.remaining.0);
            if let Left::Quote(q) = left {
                let per_lot = self.spec.quote_per_lot(maker.price).unwrap_or(u128::MAX);
                let affordable = u64::try_from(q / per_lot).unwrap_or(u64::MAX);
                size = size.min(affordable);
                if size == 0 {
                    return (left, Stop::Dust);
                }
            }
            let size = Lots(size);
            if self.book.reduce(maker.id, size).is_err() {
                // Unreachable: `size` ≤ the maker's remaining and the maker is on the book.
                return (left, Stop::NoCross);
            }
            let trade = self.trade(order, &maker, size);
            left = match left {
                Left::Lots(l) => Left::Lots(l - size.0),
                Left::Quote(q) => Left::Quote(q.saturating_sub(trade.quote)),
            };
            out.push(Event::Trade(trade));
            if size == maker.remaining {
                out.push(Event::OrderDone {
                    id: maker.id,
                    member: maker.member,
                    side: maker.side,
                });
            }
        }
    }

    /// The trade of `size` between the taker and a maker at the maker's price, with fees in the
    /// asset each side receives, rounded up (SPT-6, EXC-11).
    fn trade(&self, order: &NewOrder, maker: &RestingOrder, size: Lots) -> Trade {
        // Amounts fit: the maker's whole size at its price passed `amounts_fit` on acceptance.
        let base = self.spec.base_amount(size).unwrap_or(u128::MAX);
        let quote = self
            .spec
            .quote_amount(maker.price, size)
            .unwrap_or(u128::MAX);
        let base_fee = |bps| Fee {
            asset: Asset::Base,
            amount: fee(base, bps),
        };
        let quote_fee = |bps| Fee {
            asset: Asset::Quote,
            amount: fee(quote, bps),
        };
        let (maker_fee, taker_fee) = match order.side {
            Side::Buy => (
                quote_fee(self.spec.maker_fee_bps),
                base_fee(self.spec.taker_fee_bps),
            ),
            Side::Sell => (
                base_fee(self.spec.maker_fee_bps),
                quote_fee(self.spec.taker_fee_bps),
            ),
        };
        Trade {
            maker_order: maker.id,
            maker_member: maker.member,
            taker_order: order.id,
            taker_member: order.member,
            taker_side: order.side,
            price: maker.price,
            size,
            base,
            quote,
            maker_fee,
            taker_fee,
        }
    }

    fn rest(&mut self, order: &NewOrder, price: Ticks, remaining: Lots, out: &mut Vec<Event>) {
        let resting = RestingOrder {
            id: order.id,
            member: order.member,
            side: order.side,
            price,
            remaining,
            seq: order.seq,
        };
        if self.book.insert(resting).is_err() {
            // Unreachable: the id was checked absent and `remaining` is above zero.
            out.push(cancelled(
                order,
                Remaining::Lots(remaining),
                CancelReason::Expired,
            ));
            return;
        }
        out.push(Event::OrderRested {
            id: order.id,
            member: order.member,
            side: order.side,
            price,
            remaining,
        });
    }

    fn cancel(&mut self, id: OrderId, member: MemberId, out: &mut Vec<Event>) {
        let own = self.book.get(id).is_some_and(|o| o.member == member);
        match own.then(|| self.book.cancel(id)) {
            Some(Ok(o)) => out.push(Event::OrderCancelled {
                id: o.id,
                member: o.member,
                side: o.side,
                remaining: Remaining::Lots(o.remaining),
                reason: CancelReason::User,
            }),
            _ => out.push(Event::CancelRejected { id, member }),
        }
    }

    /// Cancels every resting order of `member`, in book order (bids best first, then asks) so
    /// the events are deterministic (EXC-22).
    fn cancel_all(&mut self, member: MemberId, out: &mut Vec<Event>) {
        let ids: Vec<OrderId> = self
            .book
            .orders()
            .filter(|o| o.member == member)
            .map(|o| o.id)
            .collect();
        for id in ids {
            self.cancel(id, member, out);
        }
    }
}

/// True when a taker on `side` with `limit` may trade at a maker's `price`.
fn crosses(side: Side, limit: Ticks, price: Ticks) -> bool {
    match side {
        Side::Buy => price <= limit,
        Side::Sell => price >= limit,
    }
}

fn done(order: &NewOrder) -> Event {
    Event::OrderDone {
        id: order.id,
        member: order.member,
        side: order.side,
    }
}

fn cancelled(order: &NewOrder, remaining: Remaining, reason: CancelReason) -> Event {
    Event::OrderCancelled {
        id: order.id,
        member: order.member,
        side: order.side,
        remaining,
        reason,
    }
}
