//! Shared generator of the engine suites (SPT-20, SPT-21): a seeded `SplitMix64` and a random
//! command source over a small member pool and a narrow price band, so orders cross, rest, cancel
//! and self-trade often. No dependency: a seed reproduces a run exactly.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;

use oxb_engine_matching::{
    Command, Lots, MarketAmount, MemberId, NewOrder, OrderId, OrderKind, Seq, Side, Ticks,
    TimeInForce,
};

/// `SplitMix64`: deterministic, fast, good enough for test inputs.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.next_u64() % (hi - lo + 1)
    }

    /// True with probability `pct` %.
    pub fn chance(&mut self, pct: u64) -> bool {
        self.next_u64() % 100 < pct
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let i = usize::try_from(self.next_u64() % items.len() as u64).unwrap();
        &items[i]
    }
}

pub const MEMBERS: [MemberId; 4] = [
    MemberId(1),
    MemberId(2),
    MemberId(3),
    MemberId(0xFFFF_0000_0000_0000_0000_0000_0000_0001),
];

/// Random book commands of one symbol. Ids are fresh except for a share of duplicates of ids the
/// generator has handed out (a duplicate of a resting id must be rejected, SPT-7).
#[derive(Debug)]
pub struct Gen {
    pub rng: Rng,
    next_id: u64,
    /// Ids handed out (some rest, some are gone): cancel targets.
    issued: Vec<(OrderId, MemberId)>,
    pub mid: u64,
    pub band: u64,
}

impl Gen {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            next_id: 1,
            issued: Vec::new(),
            mid: 1_000,
            band: 12,
        }
    }

    fn fresh_id(&mut self) -> OrderId {
        let id = OrderId(self.next_id);
        self.next_id += 1;
        id
    }

    fn member(&mut self) -> MemberId {
        *self.rng.pick(&MEMBERS)
    }

    fn price(&mut self, side: Side) -> Ticks {
        // buys a bit below mid and sells a bit above, with overlap so they cross often
        let off = self.rng.range(0, self.band);
        let skew = self.band / 3;
        let p = match side {
            Side::Buy => self.mid + skew - off,
            Side::Sell => self.mid - skew + off,
        };
        Ticks(p)
    }

    fn side(&mut self) -> Side {
        if self.rng.chance(50) {
            Side::Buy
        } else {
            Side::Sell
        }
    }

    /// One random command. `live` holds the resting ids (from the caller's book), so cancels
    /// often hit real orders.
    pub fn command(&mut self, live: &[(OrderId, MemberId)]) -> Command {
        // drift the mid slowly so levels come and go
        if self.rng.chance(2) {
            self.mid = if self.rng.chance(50) {
                self.mid + 1
            } else {
                self.mid.saturating_sub(1).max(100)
            };
        }
        let roll = self.rng.range(0, 99);
        // 0..=49 and whatever a guard below refuses: a GTC limit
        match roll {
            50..=55 => self.limit(TimeInForce::Ioc),
            56..=60 => self.limit(TimeInForce::Fok),
            61..=65 => self.limit(TimeInForce::PostOnly),
            66..=69 => self.market_base(),
            70..=72 => self.market_quote(),
            73..=87 if !live.is_empty() => {
                // own cancel, sometimes by someone else (refused)
                let &(id, owner) = self.rng.pick(live);
                let member = if self.rng.chance(85) {
                    owner
                } else {
                    self.member()
                };
                Command::Cancel { id, member }
            }
            88..=90 if !self.issued.is_empty() => {
                let &(id, owner) = self.rng.pick(&self.issued);
                Command::Cancel { id, member: owner }
            }
            91 => Command::Cancel {
                id: OrderId(u64::MAX - self.rng.range(0, 5)),
                member: self.member(),
            },
            92 => Command::CancelAll {
                member: self.member(),
            },
            93..=94 if !live.is_empty() => {
                // duplicate of a resting id (the gateway never sends one; the engine refuses it)
                let &(id, member) = self.rng.pick(live);
                let side = self.side();
                Command::Place(NewOrder {
                    id,
                    member,
                    side,
                    kind: OrderKind::Limit {
                        price: self.price(side),
                        size: Lots(self.rng.range(1, 5)),
                        tif: TimeInForce::Gtc,
                    },
                    seq: Seq(0),
                })
            }
            95 => {
                // zero size
                let side = self.side();
                let id = self.fresh_id();
                let member = self.member();
                Command::Place(NewOrder {
                    id,
                    member,
                    side,
                    kind: OrderKind::Limit {
                        price: self.price(side),
                        size: Lots(0),
                        tif: TimeInForce::Gtc,
                    },
                    seq: Seq(0),
                })
            }
            _ => self.limit(TimeInForce::Gtc),
        }
    }

    fn new_order(&mut self, side: Side, kind: OrderKind) -> Command {
        let id = self.fresh_id();
        let member = self.member();
        self.issued.push((id, member));
        if self.issued.len() > 4_096 {
            self.issued.swap_remove(0);
        }
        Command::Place(NewOrder {
            id,
            member,
            side,
            kind,
            seq: Seq(0),
        })
    }

    fn limit(&mut self, tif: TimeInForce) -> Command {
        let side = self.side();
        let price = self.price(side);
        let size = Lots(if self.rng.chance(10) {
            self.rng.range(20, 200)
        } else {
            self.rng.range(1, 20)
        });
        self.new_order(side, OrderKind::Limit { price, size, tif })
    }

    fn market_base(&mut self) -> Command {
        let side = self.side();
        let size = Lots(self.rng.range(1, 60));
        self.new_order(
            side,
            OrderKind::Market {
                amount: MarketAmount::Base(size),
            },
        )
    }

    fn market_quote(&mut self) -> Command {
        let side = self.side();
        // quote units at qptl = 1: about 1..40 lots at the mid, with dust
        let q = u128::from(self.rng.range(1, 40 * self.mid + 999));
        self.new_order(
            side,
            OrderKind::Market {
                amount: MarketAmount::Quote(q),
            },
        )
    }
}

/// The ids resting on a book, as cancel targets.
pub fn live_ids(book: &oxb_engine_matching::OrderBook) -> Vec<(OrderId, MemberId)> {
    book.orders().map(|o| (o.id, o.member)).collect()
}

/// Distinct members of a run (for the final cancel-all sweep).
pub fn members() -> BTreeSet<MemberId> {
    MEMBERS.into_iter().collect()
}

/// Resting ids kept from the events (O(1) add and remove), for runs too long to read the book
/// after every command.
#[derive(Debug, Default)]
pub struct LiveSet {
    items: Vec<(OrderId, MemberId)>,
    at: std::collections::HashMap<OrderId, usize>,
}

impl LiveSet {
    pub fn as_slice(&self) -> &[(OrderId, MemberId)] {
        &self.items
    }

    pub fn track(&mut self, events: &[oxb_engine_matching::Event]) {
        use oxb_engine_matching::Event;
        for e in events {
            match *e {
                Event::OrderRested { id, member, .. } => {
                    self.at.insert(id, self.items.len());
                    self.items.push((id, member));
                }
                Event::OrderDone { id, .. } | Event::OrderCancelled { id, .. } => self.remove(id),
                _ => {}
            }
        }
    }

    fn remove(&mut self, id: OrderId) {
        let Some(i) = self.at.remove(&id) else { return };
        self.items.swap_remove(i);
        if let Some(&(moved, _)) = self.items.get(i) {
            self.at.insert(moved, i);
        }
    }
}
