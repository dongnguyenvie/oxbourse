//! Property tests of one symbol book (SPT-21), over seeded random command streams (SPT-2, SPT-4,
//! SPT-5, SPT-6, SPT-7, SPT-8): after every command
//!
//! - the book is never crossed, and its levels add up to their orders;
//! - Σ filled ≤ order size, for the taker and for every maker;
//! - every trade price respects both limits: the maker's (a trade is at the maker's price) and the
//!   taker's (its limit, or a market order's slippage cap from the best price at arrival);
//! - what an order holds is released as filled + cancelled: lots filled plus lots left when it
//!   leaves (or still resting) equal its size, and a buy never spends more quote than its hold;
//! - makers fill in price-time order, never against their own member (SPT-5), with fees rounded
//!   up in the asset each side receives (SPT-6, EXC-11);
//! - per placed order the events follow the SPT-7 grammar.
//!
//! A failing case prints its seed and command index; rerun with that seed to reproduce.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names,
    missing_docs
)]

mod common;

use std::collections::HashMap;

use common::{Gen, live_ids, members};
use oxb_engine_matching::{
    Asset, BPS_DENOM, CancelReason, Command, Event, Lots, MarketAmount, Matcher, MemberId,
    NewOrder, OrderBook, OrderId, OrderKind, RejectReason, Remaining, RestingOrder, Side,
    SymbolSpec, Ticks, TimeInForce, Trade,
};

/// What the test knows of one order.
#[derive(Debug, Clone)]
struct Track {
    member: MemberId,
    side: Side,
    /// Size in lots; `None` for a market order sized in quote.
    size: Option<u64>,
    /// Quote amount of a quote-sized market order.
    quote_amount: Option<u128>,
    /// Limit price (limit orders) — the price its hold is taken at.
    limit: Option<Ticks>,
    filled: u64,
    quote_moved: u128,
    gone: bool,
}

struct Run {
    seed: u64,
    step: usize,
    m: Matcher,
    orders: HashMap<OrderId, Track>,
    trades: usize,
    self_trade_stops: usize,
    rests: usize,
    rejects: HashMap<RejectReason, usize>,
}

fn crosses(side: Side, limit: Ticks, price: Ticks) -> bool {
    match side {
        Side::Buy => price <= limit,
        Side::Sell => price >= limit,
    }
}

fn ceil_fee(amount: u128, bps: u32) -> u128 {
    (amount * u128::from(bps)).div_ceil(u128::from(BPS_DENOM))
}

impl Run {
    fn new(seed: u64, spec: SymbolSpec) -> Self {
        Self {
            seed,
            step: 0,
            m: Matcher::new(spec).unwrap(),
            orders: HashMap::new(),
            trades: 0,
            self_trade_stops: 0,
            rests: 0,
            rejects: HashMap::new(),
        }
    }

    fn ctx(&self) -> String {
        format!("seed {} step {}", self.seed, self.step)
    }

    fn book(&self) -> &OrderBook {
        self.m.book()
    }

    fn exec(&mut self, cmd: &Command) {
        let before_orders: Vec<RestingOrder> = self.book().orders().copied().collect();
        let mut out = Vec::new();
        self.m.execute(cmd, &mut out);
        match *cmd {
            Command::Place(o) => self.check_place(&o, &before_orders, &out),
            Command::Cancel { id, member } => self.check_cancel(id, member, &before_orders, &out),
            Command::CancelAll { member } => self.check_cancel_all(member, &before_orders, &out),
        }
        self.check_book();
        self.step += 1;
    }

    fn check_place(&mut self, o: &NewOrder, before: &[RestingOrder], out: &[Event]) {
        let ctx = self.ctx();
        assert!(!out.is_empty(), "{ctx}: a place gives events");
        if let Event::OrderRejected { id, member, reason } = out[0] {
            assert_eq!((id, member), (o.id, o.member), "{ctx}");
            assert_eq!(out.len(), 1, "{ctx}: a reject is alone: {out:?}");
            let after: Vec<RestingOrder> = self.book().orders().copied().collect();
            assert_eq!(after, before, "{ctx}: a reject leaves the book as it was");
            self.check_reject_reason(o, reason, before);
            *self.rejects.entry(reason).or_default() += 1;
            return;
        }
        assert_eq!(out[0], Event::OrderAccepted(*o), "{ctx}: accepted first");
        assert!(
            !before.iter().any(|r| r.id == o.id),
            "{ctx}: a resting id must be rejected, not accepted"
        );
        let (size, quote_amount, limit, cap) = match o.kind {
            OrderKind::Limit { price, size, .. } => (Some(size.0), None, Some(price), price),
            OrderKind::Market { amount } => {
                let best = before
                    .iter()
                    .filter(|r| r.side == o.side.opposite())
                    .map(|r| r.price)
                    .reduce(|a, b| match o.side {
                        Side::Buy => a.min(b),
                        Side::Sell => a.max(b),
                    })
                    .expect("an accepted market order had liquidity");
                let cap = self.m.spec().slippage_cap(o.side, best);
                match amount {
                    MarketAmount::Base(l) => (Some(l.0), None, None, cap),
                    MarketAmount::Quote(q) => (None, Some(q), None, cap),
                }
            }
        };
        self.orders.insert(
            o.id,
            Track {
                member: o.member,
                side: o.side,
                size,
                quote_amount,
                limit,
                filled: 0,
                quote_moved: 0,
                gone: false,
            },
        );

        // Makers in matching order before the command (price-time priority, SPT-4).
        let mut queue: Vec<RestingOrder> = before
            .iter()
            .filter(|r| r.side == o.side.opposite())
            .copied()
            .collect();
        queue.sort_by(|a, b| {
            let by_price = match o.side {
                Side::Buy => a.price.cmp(&b.price),
                Side::Sell => b.price.cmp(&a.price),
            };
            by_price.then(a.seq.cmp(&b.seq))
        });

        let body = &out[1..out.len() - 1];
        let last = out[out.len() - 1];
        let mut qi = 0usize;
        let mut i = 0usize;
        let mut partial_maker = false;
        while i < body.len() {
            let Event::Trade(t) = body[i] else {
                panic!("{ctx}: expected a trade in the body, got {:?}", body[i]);
            };
            assert!(
                !partial_maker,
                "{ctx}: no trade after a maker filled in part"
            );
            let maker = queue
                .get(qi)
                .copied()
                .unwrap_or_else(|| panic!("{ctx}: a trade past the queue"));
            assert_eq!(
                t.maker_order, maker.id,
                "{ctx}: makers fill in price-time order"
            );
            qi += 1;
            self.check_trade(o, &t, &maker, cap);
            if t.size == maker.remaining {
                assert_eq!(
                    body.get(i + 1),
                    Some(&Event::OrderDone {
                        id: maker.id,
                        member: maker.member,
                        side: maker.side
                    }),
                    "{ctx}: a maker filled in full is done right after its trade"
                );
                self.orders.get_mut(&maker.id).unwrap().gone = true;
                i += 2;
            } else {
                assert!(
                    t.size < maker.remaining,
                    "{ctx}: a fill is at most what rests"
                );
                partial_maker = true;
                i += 1;
            }
        }
        let traded = qi > 0;

        let t = self.orders[&o.id].clone();
        match last {
            Event::OrderDone { id, member, side } => {
                assert_eq!((id, member, side), (o.id, o.member, o.side), "{ctx}");
                match (t.size, t.quote_amount) {
                    (Some(s), _) => assert_eq!(t.filled, s, "{ctx}: done = filled in full"),
                    (None, Some(q)) => {
                        assert!(
                            t.quote_moved <= q,
                            "{ctx}: a quote order trades at most its amount"
                        );
                        // done before the amount: what is left buys less than one lot at the best
                        // price still within the cap (or the book ran dry of crossing lots — then
                        // it must have been cancelled instead)
                        if t.quote_moved < q {
                            let left = q - t.quote_moved;
                            let next = self.book().front(o.side.opposite()).copied();
                            let n = next.unwrap_or_else(|| {
                                panic!(
                                    "{ctx}: a quote order done with amount left needs a next maker"
                                )
                            });
                            let per_lot = self.m.spec().quote_per_lot(n.price).unwrap();
                            assert!(
                                left < per_lot,
                                "{ctx}: done with {left} left, a lot costs {per_lot}"
                            );
                        }
                    }
                    _ => unreachable!(),
                }
                self.orders.get_mut(&o.id).unwrap().gone = true;
            }
            Event::OrderRested {
                id,
                member,
                side,
                price,
                remaining,
            } => {
                assert_eq!((id, member, side), (o.id, o.member, o.side), "{ctx}");
                let OrderKind::Limit { price: lp, tif, .. } = o.kind else {
                    panic!("{ctx}: only a limit order rests");
                };
                assert!(
                    matches!(tif, TimeInForce::Gtc | TimeInForce::PostOnly),
                    "{ctx}: {tif:?} must not rest"
                );
                assert_eq!(price, lp, "{ctx}: rests at its limit");
                assert_eq!(
                    t.filled + remaining.0,
                    t.size.unwrap(),
                    "{ctx}: filled + resting = size"
                );
                let on_book = self
                    .book()
                    .get(id)
                    .copied()
                    .expect("rested order is on the book");
                assert_eq!(
                    (on_book.remaining, on_book.price, on_book.seq),
                    (remaining, lp, o.seq),
                    "{ctx}"
                );
                // a rested order does not cross the far side
                if let Some(f) = self.book().front(o.side.opposite()) {
                    assert!(
                        !crosses(o.side, lp, f.price),
                        "{ctx}: rested while it could still take"
                    );
                }
                self.rests += 1;
            }
            Event::OrderCancelled {
                id,
                member,
                side,
                remaining,
                reason,
            } => {
                assert_eq!((id, member, side), (o.id, o.member, o.side), "{ctx}");
                match (remaining, t.size, t.quote_amount) {
                    (Remaining::Lots(r), Some(s), _) => {
                        assert_eq!(t.filled + r.0, s, "{ctx}: filled + cancelled = size");
                        assert!(r.0 > 0, "{ctx}: a cancel leaves something unfilled");
                    }
                    (Remaining::Quote(r), None, Some(q)) => {
                        assert_eq!(t.quote_moved + r, q, "{ctx}: quote moved + left = amount");
                    }
                    other => panic!("{ctx}: remaining of the wrong unit {other:?}"),
                }
                match reason {
                    CancelReason::SelfTrade => {
                        self.self_trade_stops += 1;
                        let f = self
                            .book()
                            .front(o.side.opposite())
                            .copied()
                            .unwrap_or_else(|| panic!("{ctx}: self-trade stop with no maker"));
                        assert_eq!(
                            f.member, o.member,
                            "{ctx}: stopped before an own order (SPT-5)"
                        );
                        assert!(
                            crosses(o.side, cap, f.price),
                            "{ctx}: the own order crossed"
                        );
                    }
                    CancelReason::Expired => {
                        let tif_ok = matches!(
                            o.kind,
                            OrderKind::Market { .. }
                                | OrderKind::Limit {
                                    tif: TimeInForce::Ioc | TimeInForce::Fok,
                                    ..
                                }
                        );
                        assert!(tif_ok, "{ctx}: only IOC, FOK or MARKET expire");
                        if let Some(f) = self.book().front(o.side.opposite()) {
                            assert!(
                                !crosses(o.side, cap, f.price),
                                "{ctx}: expired while it could still take"
                            );
                        }
                    }
                    CancelReason::User => panic!("{ctx}: a taker is never user-cancelled"),
                }
                self.orders.get_mut(&o.id).unwrap().gone = true;
            }
            other => panic!("{ctx}: a taker ends with rested, cancelled or done, got {other:?}"),
        }

        match o.kind {
            OrderKind::Limit {
                tif: TimeInForce::PostOnly,
                ..
            } => {
                assert!(!traded, "{ctx}: post-only never takes");
            }
            OrderKind::Limit {
                tif: TimeInForce::Fok,
                size,
                ..
            } => {
                assert!(
                    matches!(last, Event::OrderDone { .. }),
                    "{ctx}: an accepted FOK fills in full, got {last:?}"
                );
                assert_eq!(t.filled, size.0, "{ctx}");
            }
            _ => {}
        }
    }

    fn check_reject_reason(&self, o: &NewOrder, reason: RejectReason, before: &[RestingOrder]) {
        let ctx = self.ctx();
        let opp: Vec<&RestingOrder> = before
            .iter()
            .filter(|r| r.side == o.side.opposite())
            .collect();
        match reason {
            RejectReason::DuplicateOrder => assert!(before.iter().any(|r| r.id == o.id), "{ctx}"),
            RejectReason::ZeroSize => {}
            RejectReason::ZeroPrice => assert!(
                matches!(o.kind, OrderKind::Limit { price, .. } if price.0 == 0),
                "{ctx}"
            ),
            RejectReason::DeadlinePassed => panic!("{ctx}: the matcher never checks a deadline"),
            RejectReason::NoLiquidity => assert!(opp.is_empty(), "{ctx}: no liquidity with makers"),
            RejectReason::PostOnlyWouldTake => {
                let OrderKind::Limit { price, .. } = o.kind else {
                    panic!("{ctx}")
                };
                assert!(opp.iter().any(|r| crosses(o.side, price, r.price)), "{ctx}");
            }
            RejectReason::FokUnfillable => {
                let OrderKind::Limit { price, size, .. } = o.kind else {
                    panic!("{ctx}")
                };
                // fillable = crossing size of other members before the first own order
                let mut q: Vec<&&RestingOrder> = opp
                    .iter()
                    .filter(|r| crosses(o.side, price, r.price))
                    .collect();
                q.sort_by(|a, b| {
                    let by_price = match o.side {
                        Side::Buy => a.price.cmp(&b.price),
                        Side::Sell => b.price.cmp(&a.price),
                    };
                    by_price.then(a.seq.cmp(&b.seq))
                });
                let mut avail = 0u64;
                for r in q {
                    if r.member == o.member {
                        break;
                    }
                    avail += r.remaining.0;
                }
                assert!(
                    avail < size.0,
                    "{ctx}: FOK refused with {avail} ≥ {} fillable",
                    size.0
                );
            }
            RejectReason::Overflow => panic!("{ctx}: no overflow at these sizes"),
        }
    }

    fn check_trade(&mut self, o: &NewOrder, t: &Trade, maker: &RestingOrder, cap: Ticks) {
        let ctx = self.ctx();
        let spec = *self.m.spec();
        assert_ne!(
            t.maker_member, t.taker_member,
            "{ctx}: no self trade (SPT-5)"
        );
        assert_eq!(
            (t.taker_order, t.taker_member, t.taker_side),
            (o.id, o.member, o.side),
            "{ctx}"
        );
        assert_eq!(t.maker_member, maker.member, "{ctx}");
        assert!(t.size.0 > 0, "{ctx}: no empty trade");
        // both limits: the maker's own price, and the taker's limit or market cap
        assert_eq!(t.price, maker.price, "{ctx}: trades at the maker's price");
        assert!(
            crosses(o.side, cap, t.price),
            "{ctx}: price {:?} past the taker's {cap:?}",
            t.price
        );
        // amounts and fees (SPT-6, EXC-11)
        assert_eq!(t.base, u128::from(t.size.0) * spec.base_per_lot, "{ctx}");
        assert_eq!(
            t.quote,
            u128::from(t.price.0) * u128::from(t.size.0) * spec.quote_per_tick_lot,
            "{ctx}"
        );
        let (maker_recv, taker_recv) = match o.side {
            Side::Buy => ((Asset::Quote, t.quote), (Asset::Base, t.base)),
            Side::Sell => ((Asset::Base, t.base), (Asset::Quote, t.quote)),
        };
        assert_eq!(
            t.maker_fee.asset, maker_recv.0,
            "{ctx}: maker fee in what it receives"
        );
        assert_eq!(
            t.taker_fee.asset, taker_recv.0,
            "{ctx}: taker fee in what it receives"
        );
        assert_eq!(
            t.maker_fee.amount,
            ceil_fee(maker_recv.1, spec.maker_fee_bps),
            "{ctx}"
        );
        assert_eq!(
            t.taker_fee.amount,
            ceil_fee(taker_recv.1, spec.taker_fee_bps),
            "{ctx}"
        );
        assert!(
            t.maker_fee.amount <= maker_recv.1 && t.taker_fee.amount <= taker_recv.1,
            "{ctx}"
        );

        for (id, is_taker) in [(t.taker_order, true), (t.maker_order, false)] {
            let tr = self
                .orders
                .get_mut(&id)
                .unwrap_or_else(|| panic!("{ctx}: unknown order {id:?}"));
            assert!(!tr.gone, "{ctx}: {id:?} trades after it left");
            tr.filled += t.size.0;
            tr.quote_moved += t.quote;
            if let Some(s) = tr.size {
                assert!(
                    tr.filled <= s,
                    "{ctx}: Σ filled {} > size {s} of {id:?}",
                    tr.filled
                );
            }
            if let Some(q) = tr.quote_amount {
                assert!(
                    tr.quote_moved <= q,
                    "{ctx}: quote moved {} > amount {q}",
                    tr.quote_moved
                );
            }
            // a buy's hold is its limit × size: it never spends more than that
            if let (Side::Buy, Some(l), Some(s)) = (tr.side, tr.limit, tr.size) {
                let hold = u128::from(l.0) * u128::from(s) * spec.quote_per_tick_lot;
                assert!(
                    tr.quote_moved <= hold,
                    "{ctx}: buy spent {} over its hold {hold}",
                    tr.quote_moved
                );
            }
            let owner = if is_taker {
                t.taker_member
            } else {
                t.maker_member
            };
            assert_eq!(tr.member, owner, "{ctx}: trade names the owner of {id:?}");
        }
        self.trades += 1;
    }

    fn check_cancel(
        &mut self,
        id: OrderId,
        member: MemberId,
        before: &[RestingOrder],
        out: &[Event],
    ) {
        let ctx = self.ctx();
        let resting = before.iter().find(|r| r.id == id).copied();
        match resting {
            Some(r) if r.member == member => {
                assert_eq!(
                    out,
                    [Event::OrderCancelled {
                        id,
                        member,
                        side: r.side,
                        remaining: Remaining::Lots(r.remaining),
                        reason: CancelReason::User
                    }],
                    "{ctx}"
                );
                assert!(
                    self.book().get(id).is_none(),
                    "{ctx}: cancelled order left the book"
                );
                let tr = self.orders.get_mut(&id).unwrap();
                assert_eq!(
                    tr.filled + r.remaining.0,
                    tr.size.unwrap(),
                    "{ctx}: filled + cancelled = size"
                );
                tr.gone = true;
            }
            _ => {
                assert_eq!(
                    out,
                    [Event::CancelRejected { id, member }],
                    "{ctx}: not open for that member"
                );
                let after: Vec<RestingOrder> = self.book().orders().copied().collect();
                assert_eq!(after, before, "{ctx}: a refused cancel changes nothing");
            }
        }
    }

    fn check_cancel_all(&mut self, member: MemberId, before: &[RestingOrder], out: &[Event]) {
        let ctx = self.ctx();
        let own: Vec<&RestingOrder> = before.iter().filter(|r| r.member == member).collect();
        assert_eq!(out.len(), own.len(), "{ctx}: one cancel per own order");
        for (e, r) in out.iter().zip(own) {
            assert_eq!(
                *e,
                Event::OrderCancelled {
                    id: r.id,
                    member,
                    side: r.side,
                    remaining: Remaining::Lots(r.remaining),
                    reason: CancelReason::User
                },
                "{ctx}: cancel-all goes in book order"
            );
            let tr = self.orders.get_mut(&r.id).unwrap();
            assert_eq!(tr.filled + r.remaining.0, tr.size.unwrap(), "{ctx}");
            tr.gone = true;
        }
        assert!(
            self.book().orders().all(|o| o.member != member),
            "{ctx}: none left"
        );
    }

    fn check_book(&self) {
        let ctx = self.ctx();
        let book = self.book();
        if let (Some(b), Some(a)) = (book.best(Side::Buy), book.best(Side::Sell)) {
            assert!(
                b.price < a.price,
                "{ctx}: book crossed: bid {:?} ≥ ask {:?}",
                b.price,
                a.price
            );
        }
        let mut n = 0usize;
        for side in [Side::Buy, Side::Sell] {
            let levels = book.depth(side, usize::MAX);
            for w in levels.windows(2) {
                let better = match side {
                    Side::Buy => w[0].price > w[1].price,
                    Side::Sell => w[0].price < w[1].price,
                };
                assert!(better, "{ctx}: depth best first");
            }
            for l in levels {
                let orders: Vec<&RestingOrder> = book.level_orders(side, l.price).collect();
                assert_eq!(orders.len(), l.count, "{ctx}: level count");
                assert!(l.count > 0, "{ctx}: no empty level");
                let total: u64 = orders.iter().map(|o| o.remaining.0).sum();
                assert_eq!(total, l.total.0, "{ctx}: level total");
                assert!(
                    orders.windows(2).all(|w| w[0].seq < w[1].seq),
                    "{ctx}: level oldest first"
                );
                for o in orders {
                    assert_eq!((o.side, o.price), (side, l.price), "{ctx}");
                    assert!(o.remaining.0 > 0, "{ctx}: nothing empty rests");
                    let tr = &self.orders[&o.id];
                    assert!(!tr.gone, "{ctx}: {:?} rests after it left", o.id);
                    assert_eq!(
                        tr.filled + o.remaining.0,
                        tr.size.unwrap(),
                        "{ctx}: filled + resting = size"
                    );
                    n += 1;
                }
            }
        }
        assert_eq!(n, book.len(), "{ctx}: index and levels agree");
    }
}

fn run(seed: u64, spec: SymbolSpec, steps: usize) -> Run {
    let mut g = Gen::new(seed);
    let mut r = Run::new(seed, spec);
    for _ in 0..steps {
        let live = live_ids(r.book());
        let mut cmd = g.command(&live);
        if let Command::Place(ref mut o) = cmd {
            // the shard stamps the stream sequence (SPT-23); here the step does it
            o.seq = oxb_engine_matching::Seq(r.step as u64 + 1);
        }
        r.exec(&cmd);
    }
    // every member cancels everything: the book empties and every order is accounted for
    for m in members() {
        r.exec(&Command::CancelAll { member: m });
    }
    assert!(
        r.book().is_empty(),
        "seed {seed}: book empty after cancel-all"
    );
    for (id, t) in &r.orders {
        assert!(t.gone, "seed {seed}: {id:?} neither rests nor left");
    }
    r
}

fn specs() -> Vec<SymbolSpec> {
    let mut a = SymbolSpec::new(1, 1);
    a.market_max_slippage_bps = 50;
    let mut b = SymbolSpec::new(1_000, 3);
    b.maker_fee_bps = 0;
    b.taker_fee_bps = 25;
    let mut c = SymbolSpec::new(7, 11);
    c.maker_fee_bps = 7;
    c.taker_fee_bps = 13;
    c.market_max_slippage_bps = 1_000;
    vec![SymbolSpec::new(1, 1), a, b, c]
}

#[test]
fn book_invariants_hold_over_random_command_streams() {
    let seeds: u64 = std::env::var("OXB_PROP_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(24);
    let mut totals = (0usize, 0usize, 0usize);
    let mut rejects: HashMap<RejectReason, usize> = HashMap::new();
    for seed in 0..seeds {
        let spec = specs()[usize::try_from(seed).unwrap() % specs().len()];
        let r = run(0x5EED_0000 + seed, spec, 2_500);
        totals.0 += r.trades;
        totals.1 += r.self_trade_stops;
        totals.2 += r.rests;
        for (k, v) in r.rejects {
            *rejects.entry(k).or_default() += v;
        }
    }
    eprintln!(
        "trades {} self-trade stops {} rests {} rejects {rejects:?}",
        totals.0, totals.1, totals.2
    );
    // the generator reaches every path the properties are about
    assert!(totals.0 > 1_000, "trades {}", totals.0);
    assert!(totals.1 > 10, "self-trade stops {}", totals.1);
    assert!(totals.2 > 1_000, "rests {}", totals.2);
    for reason in [
        RejectReason::DuplicateOrder,
        RejectReason::ZeroSize,
        RejectReason::PostOnlyWouldTake,
        RejectReason::FokUnfillable,
    ] {
        assert!(
            rejects.get(&reason).copied().unwrap_or(0) > 0,
            "no {reason:?} reached"
        );
    }
}

#[test]
fn same_commands_give_same_events() {
    // EXC-22 at the book level: two matchers fed the same stream agree event for event
    let spec = SymbolSpec::new(1, 1);
    let mut a = Matcher::new(spec).unwrap();
    let mut b = Matcher::new(spec).unwrap();
    let mut g = Gen::new(42);
    for step in 0..20_000u64 {
        let live = live_ids(a.book());
        let mut cmd = g.command(&live);
        if let Command::Place(ref mut o) = cmd {
            o.seq = oxb_engine_matching::Seq(step + 1);
        }
        let (mut ea, mut eb) = (Vec::new(), Vec::new());
        a.execute(&cmd, &mut ea);
        b.execute(&cmd, &mut eb);
        assert_eq!(ea, eb, "step {step}");
    }
    let oa: Vec<RestingOrder> = a.book().orders().copied().collect();
    let ob: Vec<RestingOrder> = b.book().orders().copied().collect();
    assert_eq!(oa, ob);
}

// ---- targeted cases of the rules the properties cover -------------------------------------

const A: MemberId = MemberId(1);
const B: MemberId = MemberId(2);

fn limit(
    id: u64,
    member: MemberId,
    side: Side,
    price: u64,
    size: u64,
    tif: TimeInForce,
    seq: u64,
) -> Command {
    Command::Place(NewOrder {
        id: OrderId(id),
        member,
        side,
        kind: OrderKind::Limit {
            price: Ticks(price),
            size: Lots(size),
            tif,
        },
        seq: oxb_engine_matching::Seq(seq),
    })
}

fn exec(m: &mut Matcher, c: &Command) -> Vec<Event> {
    let mut out = Vec::new();
    m.execute(c, &mut out);
    out
}

#[test]
fn equal_price_fills_oldest_first_and_better_price_first() {
    let mut m = Matcher::new(SymbolSpec::new(1, 1)).unwrap();
    exec(
        &mut m,
        &limit(1, A, Side::Sell, 101, 5, TimeInForce::Gtc, 1),
    );
    exec(
        &mut m,
        &limit(2, A, Side::Sell, 100, 5, TimeInForce::Gtc, 2),
    );
    exec(
        &mut m,
        &limit(3, MemberId(3), Side::Sell, 100, 5, TimeInForce::Gtc, 3),
    );
    let out = exec(
        &mut m,
        &limit(4, B, Side::Buy, 101, 12, TimeInForce::Gtc, 4),
    );
    let makers: Vec<(u64, u64, u64)> = out
        .iter()
        .filter_map(|e| match e {
            Event::Trade(t) => Some((t.maker_order.0, t.price.0, t.size.0)),
            _ => None,
        })
        .collect();
    assert_eq!(makers, vec![(2, 100, 5), (3, 100, 5), (1, 101, 2)]);
    assert!(matches!(
        out.last(),
        Some(Event::OrderDone { id: OrderId(4), .. })
    ));
    assert_eq!(m.book().get(OrderId(1)).unwrap().remaining, Lots(3));
}

#[test]
fn self_trade_prevention_cancels_the_newest_and_keeps_the_resting() {
    let mut m = Matcher::new(SymbolSpec::new(1, 1)).unwrap();
    exec(
        &mut m,
        &limit(1, B, Side::Sell, 100, 2, TimeInForce::Gtc, 1),
    );
    exec(
        &mut m,
        &limit(2, A, Side::Sell, 100, 5, TimeInForce::Gtc, 2),
    );
    let out = exec(&mut m, &limit(3, A, Side::Buy, 100, 5, TimeInForce::Gtc, 3));
    assert!(matches!(
        out[1],
        Event::Trade(Trade {
            maker_order: OrderId(1),
            size: Lots(2),
            ..
        })
    ));
    assert_eq!(
        out.last(),
        Some(&Event::OrderCancelled {
            id: OrderId(3),
            member: A,
            side: Side::Buy,
            remaining: Remaining::Lots(Lots(3)),
            reason: CancelReason::SelfTrade
        })
    );
    assert_eq!(
        m.book().get(OrderId(2)).unwrap().remaining,
        Lots(5),
        "the resting own order stays"
    );
    assert!(
        m.book().get(OrderId(3)).is_none(),
        "the newest does not rest"
    );
}

#[test]
fn fok_is_rejected_whole_when_an_own_order_stands_in_the_way() {
    let mut m = Matcher::new(SymbolSpec::new(1, 1)).unwrap();
    exec(
        &mut m,
        &limit(1, A, Side::Sell, 100, 5, TimeInForce::Gtc, 1),
    );
    exec(
        &mut m,
        &limit(2, B, Side::Sell, 101, 10, TimeInForce::Gtc, 2),
    );
    let out = exec(&mut m, &limit(3, A, Side::Buy, 101, 5, TimeInForce::Fok, 3));
    assert_eq!(
        out,
        vec![Event::OrderRejected {
            id: OrderId(3),
            member: A,
            reason: RejectReason::FokUnfillable
        }]
    );
}

#[test]
fn quote_market_buy_spends_at_most_its_amount_and_stops_on_dust() {
    let mut m = Matcher::new(SymbolSpec::new(1, 1)).unwrap();
    exec(
        &mut m,
        &limit(1, A, Side::Sell, 100, 3, TimeInForce::Gtc, 1),
    );
    exec(
        &mut m,
        &limit(2, A, Side::Sell, 102, 3, TimeInForce::Gtc, 2),
    );
    let out = exec(
        &mut m,
        &Command::Place(NewOrder {
            id: OrderId(3),
            member: B,
            side: Side::Buy,
            kind: OrderKind::Market {
                amount: MarketAmount::Quote(450),
            },
            seq: oxb_engine_matching::Seq(3),
        }),
    );
    let spent: u128 = out
        .iter()
        .filter_map(|e| {
            if let Event::Trade(t) = e {
                Some(t.quote)
            } else {
                None
            }
        })
        .sum();
    // 3 × 100 then 1 × 102 = 402; 48 left buys no lot at 102
    assert_eq!(spent, 402);
    assert!(matches!(
        out.last(),
        Some(Event::OrderDone { id: OrderId(3), .. })
    ));
}

#[test]
fn market_order_stops_at_the_slippage_cap() {
    let mut spec = SymbolSpec::new(1, 1);
    spec.market_max_slippage_bps = 100; // 1 %
    let mut m = Matcher::new(spec).unwrap();
    exec(
        &mut m,
        &limit(1, A, Side::Sell, 1_000, 1, TimeInForce::Gtc, 1),
    );
    exec(
        &mut m,
        &limit(2, A, Side::Sell, 1_010, 1, TimeInForce::Gtc, 2),
    );
    exec(
        &mut m,
        &limit(3, A, Side::Sell, 1_011, 1, TimeInForce::Gtc, 3),
    );
    let out = exec(
        &mut m,
        &Command::Place(NewOrder {
            id: OrderId(4),
            member: B,
            side: Side::Buy,
            kind: OrderKind::Market {
                amount: MarketAmount::Base(Lots(3)),
            },
            seq: oxb_engine_matching::Seq(4),
        }),
    );
    let prices: Vec<u64> = out
        .iter()
        .filter_map(|e| {
            if let Event::Trade(t) = e {
                Some(t.price.0)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(prices, vec![1_000, 1_010]);
    assert_eq!(
        out.last(),
        Some(&Event::OrderCancelled {
            id: OrderId(4),
            member: B,
            side: Side::Buy,
            remaining: Remaining::Lots(Lots(1)),
            reason: CancelReason::Expired
        })
    );
}

#[test]
fn fees_round_up_in_the_received_asset() {
    let mut spec = SymbolSpec::new(3, 1);
    spec.maker_fee_bps = 10;
    spec.taker_fee_bps = 10;
    let mut m = Matcher::new(spec).unwrap();
    exec(&mut m, &limit(1, A, Side::Sell, 7, 1, TimeInForce::Gtc, 1));
    let out = exec(&mut m, &limit(2, B, Side::Buy, 7, 1, TimeInForce::Gtc, 2));
    let Event::Trade(t) = out[1] else {
        panic!("{out:?}")
    };
    // the taker buys 3 base: fee ceil(3 × 10 / 10 000) = 1; the maker gets 7 quote: fee 1
    assert_eq!((t.base, t.quote), (3, 7));
    assert_eq!((t.taker_fee.asset, t.taker_fee.amount), (Asset::Base, 1));
    assert_eq!((t.maker_fee.asset, t.maker_fee.amount), (Asset::Quote, 1));
}

#[test]
fn cancel_is_refused_for_another_member_and_for_an_unknown_id() {
    let mut m = Matcher::new(SymbolSpec::new(1, 1)).unwrap();
    exec(&mut m, &limit(1, A, Side::Buy, 100, 5, TimeInForce::Gtc, 1));
    let out = exec(
        &mut m,
        &Command::Cancel {
            id: OrderId(1),
            member: B,
        },
    );
    assert_eq!(
        out,
        vec![Event::CancelRejected {
            id: OrderId(1),
            member: B
        }]
    );
    let out = exec(
        &mut m,
        &Command::Cancel {
            id: OrderId(9),
            member: A,
        },
    );
    assert_eq!(
        out,
        vec![Event::CancelRejected {
            id: OrderId(9),
            member: A
        }]
    );
    assert_eq!(m.book().len(), 1);
}

#[test]
fn a_zero_price_limit_is_refused_and_a_quote_market_taker_cannot_panic_on_it() {
    let mut m = Matcher::new(SymbolSpec::new(1, 1)).unwrap();
    let out = exec(&mut m, &limit(1, A, Side::Sell, 0, 5, TimeInForce::Gtc, 1));
    assert_eq!(
        out,
        vec![Event::OrderRejected {
            id: OrderId(1),
            member: A,
            reason: RejectReason::ZeroPrice
        }]
    );
    assert!(m.book().is_empty());
    // no resting zero-price order, so a quote-sized market buy has nothing to divide by
    exec(
        &mut m,
        &limit(2, A, Side::Sell, 100, 5, TimeInForce::Gtc, 2),
    );
    let out = exec(
        &mut m,
        &Command::Place(NewOrder {
            id: OrderId(3),
            member: B,
            side: Side::Buy,
            kind: OrderKind::Market {
                amount: MarketAmount::Quote(1_000),
            },
            seq: oxb_engine_matching::Seq(3),
        }),
    );
    assert!(
        out.iter()
            .any(|e| matches!(e, Event::Trade(t) if t.price.0 == 100))
    );
}

#[test]
fn overflowing_amounts_are_rejected_before_any_fill() {
    let mut m = Matcher::new(SymbolSpec::new(u128::MAX / 2, 1)).unwrap();
    let out = exec(&mut m, &limit(1, A, Side::Buy, 100, 5, TimeInForce::Gtc, 1));
    assert_eq!(
        out,
        vec![Event::OrderRejected {
            id: OrderId(1),
            member: A,
            reason: RejectReason::Overflow
        }]
    );
    assert!(m.book().is_empty());
}
