//! The state of one symbol's public market, fed by engine events (MKD-10, MKD-12).

use std::collections::{BTreeMap, HashMap, VecDeque};

use oxb_engine_matching::{CancelReason, Event, OrderId, Remaining, Side};
use serde_json::json;

use super::feed::levels;

/// Trades a view keeps for the recent-trades read (MKD-31).
pub const RECENT_TRADES: usize = 50;

/// Depth levels: price in ticks to total lots.
type Levels = BTreeMap<u64, u128>;

/// A resting order as the view tracks it.
#[derive(Debug, Clone, Copy)]
struct Resting {
    side: Side,
    price: u64,
    remaining: u128,
}

/// A depth snapshot: `last_update_id` is the id of the last diff applied (MKD-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepthSnapshot {
    /// Id of the last diff in the snapshot.
    pub last_update_id: u64,
    /// Bids, best (highest) first: price in ticks, lots.
    pub bids: Vec<(u64, u128)>,
    /// Asks, best (lowest) first: price in ticks, lots.
    pub asks: Vec<(u64, u128)>,
}

/// An incremental depth update: the levels whose total changed, `0` lots = level removed.
/// `first_update_id` (`U`) and `last_update_id` (`u`) bound the ids it covers; the view issues one
/// id per diff, so `U == u` (MKD-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepthDiff {
    /// `U`.
    pub first_update_id: u64,
    /// `u`.
    pub last_update_id: u64,
    /// Changed bid levels.
    pub bids: Vec<(u64, u128)>,
    /// Changed ask levels.
    pub asks: Vec<(u64, u128)>,
}

impl DepthDiff {
    /// The `depth.<symbol>` frame data: `{ U, u, b, a }`.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        json!({ "U": self.first_update_id, "u": self.last_update_id,
                "b": levels(&self.bids), "a": levels(&self.asks) })
    }
}

/// One public fill (MKD-10): no member or order ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicTrade {
    /// Per-symbol trade number, from 1.
    pub id: u64,
    /// Price in ticks.
    pub price: u64,
    /// Size in lots.
    pub size: u64,
    /// Side of the taker.
    pub taker_side: Side,
}

impl PublicTrade {
    /// The `trades.<symbol>` frame data (MKD-13, MKD-25): `side` is the taker's, lower-case.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        let side = match self.taker_side {
            Side::Buy => "buy",
            Side::Sell => "sell",
        };
        json!({ "id": self.id, "price": self.price.to_string(), "qty": self.size.to_string(),
                "side": side })
    }
}

/// The ticker: last price and the best bid and ask with their totals.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ticker {
    /// Price of the last trade, ticks.
    pub last: Option<u64>,
    /// Best bid: price, lots.
    pub bid: Option<(u64, u128)>,
    /// Best ask: price, lots.
    pub ask: Option<(u64, u128)>,
}

impl Ticker {
    /// The `ticker.<symbol>` frame data.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        let level = |l: Option<(u64, u128)>| l.map(|(p, q)| [p.to_string(), q.to_string()]);
        json!({ "last": self.last.map(|p| p.to_string()), "bid": level(self.bid),
                "ask": level(self.ask) })
    }
}

/// What applying a record changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Update {
    /// The depth diff, when a level changed.
    pub depth: Option<DepthDiff>,
    /// Fills, in order.
    pub trades: Vec<PublicTrade>,
    /// The ticker, when it differs from before.
    pub ticker: Option<Ticker>,
}

/// The public view of one symbol.
#[derive(Debug, Default)]
pub struct MarketView {
    bids: Levels,
    asks: Levels,
    orders: HashMap<OrderId, Resting>,
    update_id: u64,
    trade_id: u64,
    /// The last [`RECENT_TRADES`] fills, oldest first.
    recent: VecDeque<PublicTrade>,
    ticker: Ticker,
}

impl MarketView {
    /// The top `limit` levels per side with `lastUpdateId`.
    #[must_use]
    pub fn snapshot(&self, limit: usize) -> DepthSnapshot {
        DepthSnapshot {
            last_update_id: self.update_id,
            bids: self
                .bids
                .iter()
                .rev()
                .take(limit)
                .map(|(p, q)| (*p, *q))
                .collect(),
            asks: self
                .asks
                .iter()
                .take(limit)
                .map(|(p, q)| (*p, *q))
                .collect(),
        }
    }

    /// The last [`RECENT_TRADES`] fills, oldest first.
    #[must_use]
    pub fn recent_trades(&self) -> Vec<PublicTrade> {
        self.recent.iter().cloned().collect()
    }

    /// The current ticker.
    #[must_use]
    pub fn ticker(&self) -> Ticker {
        self.ticker.clone()
    }

    fn side_mut(&mut self, side: Side) -> &mut Levels {
        match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        }
    }

    fn add(&mut self, side: Side, price: u64, lots: u128, changed: &mut Vec<(Side, u64)>) {
        *self.side_mut(side).entry(price).or_default() += lots;
        changed.push((side, price));
    }

    fn sub(&mut self, side: Side, price: u64, lots: u128, changed: &mut Vec<(Side, u64)>) {
        let levels = self.side_mut(side);
        if let Some(total) = levels.get_mut(&price) {
            *total = total.saturating_sub(lots);
            if *total == 0 {
                levels.remove(&price);
            }
        }
        changed.push((side, price));
    }

    /// Applies the events of one record (one command, SPT-7) and says what changed.
    pub fn apply(&mut self, events: &[Event]) -> Update {
        let mut changed = Vec::new();
        let mut trades = Vec::new();
        for event in events {
            match *event {
                Event::OrderRested {
                    id,
                    side,
                    price,
                    remaining,
                    ..
                } => {
                    let lots = u128::from(remaining.0);
                    self.orders.insert(
                        id,
                        Resting {
                            side,
                            price: price.0,
                            remaining: lots,
                        },
                    );
                    self.add(side, price.0, lots, &mut changed);
                }
                Event::Trade(t) => {
                    let maker_side = t.taker_side.opposite();
                    let lots = u128::from(t.size.0);
                    if let Some(o) = self.orders.get_mut(&t.maker_order) {
                        o.remaining = o.remaining.saturating_sub(lots);
                        if o.remaining == 0 {
                            self.orders.remove(&t.maker_order);
                        }
                    }
                    self.sub(maker_side, t.price.0, lots, &mut changed);
                    self.trade_id += 1;
                    let trade = PublicTrade {
                        id: self.trade_id,
                        price: t.price.0,
                        size: t.size.0,
                        taker_side: t.taker_side,
                    };
                    if self.recent.len() == RECENT_TRADES {
                        self.recent.pop_front();
                    }
                    self.recent.push_back(trade.clone());
                    trades.push(trade);
                }
                Event::OrderCancelled {
                    id,
                    remaining,
                    reason: CancelReason::User,
                    ..
                } => {
                    // a user cancel of a resting order: the view knows its level
                    if let Some(o) = self.orders.remove(&id) {
                        let lots = match remaining {
                            Remaining::Lots(l) => u128::from(l.0),
                            Remaining::Quote(_) => o.remaining,
                        };
                        self.sub(o.side, o.price, lots, &mut changed);
                    }
                }
                _ => {}
            }
        }
        self.finish(changed, trades)
    }

    fn finish(&mut self, changed: Vec<(Side, u64)>, trades: Vec<PublicTrade>) -> Update {
        let mut update = Update {
            trades,
            ..Update::default()
        };
        if !changed.is_empty() {
            let mut bids = BTreeMap::new();
            let mut asks = BTreeMap::new();
            for (side, price) in changed {
                let total = self.side_mut(side).get(&price).copied().unwrap_or(0);
                match side {
                    Side::Buy => bids.insert(price, total),
                    Side::Sell => asks.insert(price, total),
                };
            }
            self.update_id += 1;
            // bids best first, like a snapshot
            update.depth = Some(DepthDiff {
                first_update_id: self.update_id,
                last_update_id: self.update_id,
                bids: bids.into_iter().rev().collect(),
                asks: asks.into_iter().collect(),
            });
        }
        let ticker = Ticker {
            last: update.trades.last().map(|t| t.price).or(self.ticker.last),
            bid: self.bids.iter().next_back().map(|(p, q)| (*p, *q)),
            ask: self.asks.iter().next().map(|(p, q)| (*p, *q)),
        };
        if ticker != self.ticker {
            self.ticker = ticker.clone();
            update.ticker = Some(ticker);
        }
        update
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trade_frame_carries_a_lower_case_side() {
        // MKD-25: `side` is the taker's, `buy` | `sell`.
        for (taker_side, want) in [(Side::Buy, "buy"), (Side::Sell, "sell")] {
            let trade = PublicTrade {
                id: 1,
                price: 10,
                size: 2,
                taker_side,
            };
            let data = trade.to_json();
            assert_eq!(data["side"], want);
            assert!(data.get("takerSide").is_none());
        }
    }

    fn keys(v: &serde_json::Value) -> Vec<&str> {
        let mut k: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        k.sort_unstable();
        k
    }

    #[test]
    fn public_frames_have_the_mkd_13_shapes() {
        // OXB-14.8: MKD-13 and MKD-25 agree on these shapes; the web reads exactly these keys.
        let depth = DepthDiff {
            first_update_id: 4,
            last_update_id: 4,
            bids: vec![(100, 2)],
            asks: vec![(101, 0)],
        }
        .to_json();
        assert_eq!(keys(&depth), ["U", "a", "b", "u"]);
        assert_eq!(depth["b"], serde_json::json!([["100", "2"]]));
        assert_eq!(depth["a"], serde_json::json!([["101", "0"]]));
        let trade = PublicTrade {
            id: 1,
            price: 10,
            size: 2,
            taker_side: Side::Buy,
        }
        .to_json();
        assert_eq!(keys(&trade), ["id", "price", "qty", "side"]);
        assert_eq!(
            (trade["price"].as_str(), trade["qty"].as_str()),
            (Some("10"), Some("2"))
        );
        let ticker = Ticker {
            last: Some(10),
            bid: Some((9, 3)),
            ask: None,
        }
        .to_json();
        assert_eq!(keys(&ticker), ["ask", "bid", "last"]);
        assert_eq!(ticker["bid"], serde_json::json!(["9", "3"]));
        assert!(ticker["ask"].is_null());
    }
}
