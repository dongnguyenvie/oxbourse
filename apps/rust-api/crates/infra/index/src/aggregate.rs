//! The pure index computation (MKD-2, MKD-3, MKD-8, MKD-9) and the circuit breaker (MKD-14): no
//! clock, no I/O, ordered maps only, so the same ticks and times give the same index on every run
//! (EXC-22).

use std::collections::BTreeMap;

use oxb_infra_feeds::Tick;
use rust_decimal::Decimal;

use crate::{
    BreakerAction, BreakerEvent, BreakerReason, IndexConfig, IndexTick, OUTLIER_MIN_SOURCES,
    SourcePrice, SourceStatus,
};

/// The latest price of one source.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Latest {
    price: Decimal,
    ts_ms: i64,
}

/// The result of [`Aggregator::compute`] for one symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computed {
    /// The symbol.
    pub symbol: String,
    /// The grid time computed.
    pub at_ms: i64,
    /// The index tick, or `None` when no used source is left (MKD-2: not published).
    pub tick: Option<IndexTick>,
    /// The sources excluded as outliers at this tick (MKD-3), for the metric.
    pub outliers: Vec<String>,
    /// Fresh priced sources (weight above 0, not stale) at this step (MKD-9, MKD-14).
    pub fresh: usize,
    /// Fresh sources left after the outlier check (MKD-9, MKD-14).
    pub used: usize,
    /// Every source price known for the symbol with its status, as the tick lists them.
    pub sources: Vec<SourcePrice>,
}

/// Latest source prices per symbol, and the index computed from them.
#[derive(Debug, Clone, Default)]
pub struct Aggregator {
    cfg: IndexConfig,
    books: BTreeMap<String, BTreeMap<String, Latest>>,
}

impl Aggregator {
    /// An aggregator with no prices yet.
    #[must_use]
    pub fn new(cfg: IndexConfig) -> Self {
        Self {
            cfg,
            books: BTreeMap::new(),
        }
    }

    /// The settings.
    #[must_use]
    pub fn config(&self) -> &IndexConfig {
        &self.cfg
    }

    /// Records `tick` as its source's latest price of its symbol. A tick older than the one
    /// already held for that source, or with a price that is not positive, is ignored; returns
    /// whether it was kept.
    pub fn apply(&mut self, tick: &Tick) -> bool {
        if tick.price <= Decimal::ZERO {
            return false;
        }
        let book = self.books.entry(tick.symbol.clone()).or_default();
        match book.get(&tick.source) {
            Some(have) if have.ts_ms > tick.ts_ms => false,
            _ => {
                book.insert(
                    tick.source.clone(),
                    Latest {
                        price: tick.price,
                        ts_ms: tick.ts_ms,
                    },
                );
                true
            }
        }
    }

    /// The symbols with at least one price, in order.
    pub fn symbols(&self) -> impl Iterator<Item = &str> {
        self.books.keys().map(String::as_str)
    }

    /// The index of every symbol at `at_ms`, in symbol order.
    #[must_use]
    pub fn compute_all(&self, at_ms: i64) -> Vec<Computed> {
        self.books.keys().map(|s| self.compute(s, at_ms)).collect()
    }

    /// The index of `symbol` at `at_ms` (MKD-2, MKD-3, MKD-8, MKD-9):
    /// 1. a source of weight 0 is watched (listed, never priced); one whose price is older than
    ///    `stale_ms` at `at_ms` is stale;
    /// 2. with at least [`OUTLIER_MIN_SOURCES`] fresh sources, one more than `outlier_bps` from
    ///    the weighted median of the other fresh ones is an outlier;
    /// 3. the index is the weighted median of the rest (with equal weights the plain median, the
    ///    mean of the middle two for an even count), `degraded` below the quorum, absent when no
    ///    source is left.
    #[must_use]
    pub fn compute(&self, symbol: &str, at_ms: i64) -> Computed {
        let empty = BTreeMap::new();
        let book = self.books.get(symbol).unwrap_or(&empty);
        let is_stale = |l: &Latest| at_ms.saturating_sub(l.ts_ms) > self.cfg.stale_ms;
        // (source, price, weight) of the fresh priced sources, in source order.
        let fresh: Vec<(&String, Decimal, u32)> = book
            .iter()
            .filter(|(s, l)| self.cfg.weight(s) > 0 && !is_stale(l))
            .map(|(s, l)| (s, l.price, self.cfg.weight(s)))
            .collect();
        let mut outliers = Vec::new();
        if fresh.len() >= OUTLIER_MIN_SOURCES {
            for (i, (source, price, _)) in fresh.iter().enumerate() {
                let others: Vec<(Decimal, u32)> = fresh
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, (_, p, w))| (*p, *w))
                    .collect();
                if let Some(m) = weighted_median(others)
                    && is_outlier(*price, m, self.cfg.outlier_bps)
                {
                    outliers.push((*source).clone());
                }
            }
        }
        let used: Vec<(Decimal, u32)> = fresh
            .iter()
            .filter(|(s, _, _)| !outliers.contains(*s))
            .map(|(_, p, w)| (*p, *w))
            .collect();
        let used_count = used.len();
        let sources: Vec<SourcePrice> = book
            .iter()
            .map(|(source, l)| SourcePrice {
                source: source.clone(),
                price: l.price,
                ts_ms: l.ts_ms,
                status: if self.cfg.weight(source) == 0 {
                    SourceStatus::Watched
                } else if is_stale(l) {
                    SourceStatus::Stale
                } else if outliers.contains(source) {
                    SourceStatus::Outlier
                } else {
                    SourceStatus::Used
                },
            })
            .collect();
        let tick = weighted_median(used).map(|price| IndexTick {
            id: IndexTick::event_id(symbol, at_ms),
            symbol: symbol.to_owned(),
            at_ms,
            price: price.normalize(),
            degraded: used_count < self.cfg.quorum,
            sources: sources.clone(),
        });
        Computed {
            symbol: symbol.to_owned(),
            at_ms,
            tick,
            outliers,
            fresh: fresh.len(),
            used: used_count,
            sources,
        }
    }
}

/// The weighted median of `(price, weight)` pairs (MKD-8): sorted by price, the price where the
/// cumulative weight first reaches half the total; exactly half takes the mean of that price and
/// the next. Equal weights give the plain median. `None` when empty or weightless.
fn weighted_median(mut values: Vec<(Decimal, u32)>) -> Option<Decimal> {
    values.sort_unstable();
    let total: u64 = values.iter().map(|(_, w)| u64::from(*w)).sum();
    if total == 0 {
        return None;
    }
    let mut cumulative = 0u64;
    for (i, (price, w)) in values.iter().enumerate() {
        cumulative += u64::from(*w);
        if cumulative * 2 >= total {
            if cumulative * 2 == total
                && let Some((next, _)) = values.get(i + 1)
            {
                return Some((price + next) / Decimal::TWO);
            }
            return Some(*price);
        }
    }
    None
}

/// Whether `price` is more than `bps` basis points from `reference`.
fn is_outlier(price: Decimal, reference: Decimal, bps: u32) -> bool {
    if reference <= Decimal::ZERO {
        return true;
    }
    (price - reference).abs() * Decimal::from(10_000u32) > Decimal::from(bps) * reference
}

/// The state of one symbol's breaker.
#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    /// Publishing; `last` is the last published price, `None` right after a reset (not
    /// jump-checked) or before the first tick.
    Normal { last: Option<Decimal> },
    /// Frozen since a trip: `passing_since` is the first of the current run of passing steps,
    /// `prev` the price computed at the step before (the jump check while frozen).
    Frozen {
        reason: BreakerReason,
        passing_since: Option<i64>,
        prev: Option<Decimal>,
    },
}

/// What one grid step of one symbol gives after the breaker (MKD-14).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BreakerStep {
    /// The tick to publish, `None` while frozen or without a used source.
    pub tick: Option<IndexTick>,
    /// The trip or reset that happened at this step.
    pub event: Option<BreakerEvent>,
    /// Whether the index is frozen after this step.
    pub frozen: bool,
}

/// The circuit breakers of every symbol (MKD-14): a pure function of their state and each step's
/// [`Computed`], so the same steps trip and reset them at the same times live and on a replay.
///
/// A step **fails** on a disagreement (at least `quorum` fresh sources, fewer used) or a jump
/// (the price more than `max_jump_bps` from the reference: the last published price while
/// publishing, the price of the previous step while frozen, so a stable new level counts as
/// passing). A failing step trips a publishing breaker; `breaker_reset_ms` of consecutive steps
/// with a price that pass both checks reset a frozen one, and the reset step publishes its tick
/// without a jump check. Fewer fresh sources than the quorum is never a trip (MKD-2).
#[derive(Debug, Clone, Default)]
pub struct Breaker {
    states: BTreeMap<String, State>,
}

impl Breaker {
    /// Every breaker closed (publishing).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `symbol`'s index is frozen.
    #[must_use]
    pub fn is_frozen(&self, symbol: &str) -> bool {
        matches!(self.states.get(symbol), Some(State::Frozen { .. }))
    }

    /// Steps `c` (one symbol at one grid time) through its breaker.
    pub fn step(&mut self, cfg: &IndexConfig, c: Computed) -> BreakerStep {
        let at = c.at_ms;
        let price = c.tick.as_ref().map(|t| t.price);
        let disagreement = c.fresh >= cfg.quorum && c.used < cfg.quorum;
        let jumped = |reference: Option<Decimal>| match (price, reference) {
            (Some(p), Some(r)) => is_outlier(p, r, cfg.max_jump_bps),
            _ => false,
        };
        let state = self
            .states
            .entry(c.symbol.clone())
            .or_insert(State::Normal { last: None });
        let event = |action, reason, c: &Computed| BreakerEvent {
            id: BreakerEvent::event_id(&c.symbol, c.at_ms),
            symbol: c.symbol.clone(),
            at_ms: c.at_ms,
            breaker: action,
            reason,
            sources: c.sources.clone(),
        };
        match state {
            State::Normal { last } => {
                let reason = if disagreement {
                    Some(BreakerReason::Disagreement)
                } else if jumped(*last) {
                    Some(BreakerReason::Jump)
                } else {
                    None
                };
                if let Some(reason) = reason {
                    let ev = event(BreakerAction::Tripped, reason, &c);
                    *state = State::Frozen {
                        reason,
                        passing_since: None,
                        prev: price,
                    };
                    return BreakerStep {
                        tick: None,
                        event: Some(ev),
                        frozen: true,
                    };
                }
                if let Some(p) = price {
                    *last = Some(p);
                }
                BreakerStep {
                    tick: c.tick,
                    event: None,
                    frozen: false,
                }
            }
            State::Frozen {
                reason,
                passing_since,
                prev,
            } => {
                let passing = price.is_some() && !disagreement && !jumped(*prev);
                *prev = price;
                if !passing {
                    *passing_since = None;
                    return BreakerStep {
                        tick: None,
                        event: None,
                        frozen: true,
                    };
                }
                let since = *passing_since.get_or_insert(at);
                if at.saturating_sub(since) < cfg.breaker_reset_ms {
                    return BreakerStep {
                        tick: None,
                        event: None,
                        frozen: true,
                    };
                }
                let ev = event(BreakerAction::Reset, *reason, &c);
                *state = State::Normal { last: price };
                BreakerStep {
                    tick: c.tick,
                    event: Some(ev),
                    frozen: false,
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::str::FromStr;

    use super::*;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn tick(source: &str, price: &str, ts_ms: i64) -> Tick {
        Tick {
            source: source.into(),
            symbol: "BTCUSDT".into(),
            price: d(price),
            ts_ms,
        }
    }

    fn agg(ticks: &[Tick]) -> Aggregator {
        let mut a = Aggregator::new(IndexConfig::default());
        for t in ticks {
            assert!(a.apply(t));
        }
        a
    }

    #[test]
    fn median_and_degraded() {
        // Three sources: the middle one.
        let a = agg(&[
            tick("a", "100", 1000),
            tick("b", "100.4", 1000),
            tick("c", "99.8", 1000),
        ]);
        let t = a.compute("BTCUSDT", 1000).tick.unwrap();
        assert_eq!(t.price, d("100"));
        assert!(!t.degraded);
        assert_eq!(t.id, "index.BTCUSDT.1000");

        // Two sources: the mean (no outlier check below three, MKD-3).
        let a = agg(&[tick("a", "100", 1000), tick("b", "103", 1000)]);
        let t = a.compute("BTCUSDT", 1000).tick.unwrap();
        assert_eq!(t.price, d("101.5"));
        assert!(!t.degraded);

        // Two far apart sources both stay: no majority to tell which is wrong.
        let a = agg(&[tick("a", "100", 1000), tick("b", "200", 1000)]);
        let t = a.compute("BTCUSDT", 1000).tick.unwrap();
        assert_eq!(t.price, d("150"));
        assert!(t.sources.iter().all(|s| s.status == SourceStatus::Used));

        // One source: degraded.
        let a = agg(&[tick("a", "100", 1000)]);
        let t = a.compute("BTCUSDT", 1000).tick.unwrap();
        assert_eq!(t.price, d("100"));
        assert!(t.degraded);

        // None: no tick, also for an unknown symbol.
        assert!(
            Aggregator::default()
                .compute("BTCUSDT", 1000)
                .tick
                .is_none()
        );
        assert!(a.compute("ETHUSDT", 1000).tick.is_none());
    }

    #[test]
    fn median_of_four_is_mean_of_middle_two() {
        let a = agg(&[
            tick("a", "100.0", 1000),
            tick("b", "100.2", 1000),
            tick("c", "100.4", 1000),
            tick("d", "100.6", 1000),
        ]);
        assert_eq!(a.compute("BTCUSDT", 1000).tick.unwrap().price, d("100.3"));
    }

    #[test]
    fn outlier_excluded() {
        // 100 bps is the default: `d` is 50 % away from the median of the others.
        let a = agg(&[
            tick("a", "100", 1000),
            tick("b", "100.1", 1000),
            tick("c", "100.2", 1000),
            tick("d", "150", 1000),
        ]);
        let c = a.compute("BTCUSDT", 1000);
        assert_eq!(c.outliers, vec!["d".to_owned()]);
        let t = c.tick.unwrap();
        assert_eq!(t.price, d("100.1"));
        assert!(!t.degraded);
        let status = |name: &str| t.sources.iter().find(|s| s.source == name).unwrap().status;
        assert_eq!(status("d"), SourceStatus::Outlier);
        assert_eq!(status("a"), SourceStatus::Used);

        // With three sources each is measured against the mean of the other two, so one at 1.4 %
        // is excluded and the two close ones stay.
        let a = agg(&[
            tick("a", "100", 1000),
            tick("b", "100.2", 1000),
            tick("c", "101.5", 1000),
        ]);
        let c = a.compute("BTCUSDT", 1000);
        assert_eq!(c.outliers, vec!["c".to_owned()]);
        assert_eq!(c.tick.unwrap().price, d("100.1"));

        // MKD-3: a tick where every fresh source is an outlier is not published.
        let a = agg(&[
            tick("a", "100", 1000),
            tick("b", "100.2", 1000),
            tick("c", "105", 1000),
        ]);
        let c = a.compute("BTCUSDT", 1000);
        assert_eq!(c.outliers.len(), 3);
        assert!(c.tick.is_none());

        // Exactly at the threshold stays in (strictly greater excludes).
        let a = agg(&[
            tick("a", "100", 1000),
            tick("b", "100", 1000),
            tick("c", "101", 1000),
        ]);
        assert!(a.compute("BTCUSDT", 1000).outliers.is_empty());
        let a = agg(&[
            tick("a", "100", 1000),
            tick("b", "100", 1000),
            tick("c", "101.01", 1000),
        ]);
        assert_eq!(a.compute("BTCUSDT", 1000).outliers, vec!["c".to_owned()]);
    }

    #[test]
    fn stale_source() {
        let a = agg(&[
            tick("a", "100", 1000),
            tick("b", "100", 4000),
            tick("c", "100", 4000),
        ]);
        // At the limit (3000 ms) the price is still fresh.
        let t = a.compute("BTCUSDT", 4000).tick.unwrap();
        assert!(t.sources.iter().all(|s| s.status == SourceStatus::Used));
        // One ms later `a` is stale and out of the median, but still listed.
        let t = a.compute("BTCUSDT", 4001).tick.unwrap();
        let sa = t.sources.iter().find(|s| s.source == "a").unwrap();
        assert_eq!(sa.status, SourceStatus::Stale);
        assert_eq!(t.sources.len(), 3);
        // Everything stale: nothing is published (MKD-2).
        assert!(a.compute("BTCUSDT", 7001).tick.is_none());
        // Stale ones do not take part in the outlier check: two fresh sources, no exclusion.
        let a = agg(&[
            tick("a", "100", 1000),
            tick("b", "150", 4000),
            tick("c", "100", 4000),
        ]);
        assert!(a.compute("BTCUSDT", 4001).outliers.is_empty());
    }

    #[test]
    fn apply_ignores_older_and_non_positive() {
        let mut a = Aggregator::default();
        assert!(a.apply(&tick("a", "100", 2000)));
        assert!(!a.apply(&tick("a", "90", 1000)), "older than the held one");
        assert!(!a.apply(&tick("a", "0", 3000)));
        assert!(!a.apply(&tick("a", "-1", 3000)));
        assert!(a.apply(&tick("a", "101", 2000)), "same timestamp replaces");
        assert_eq!(a.compute("BTCUSDT", 2000).tick.unwrap().price, d("101"));
    }

    #[test]
    fn same_ticks_in_any_source_order_give_the_same_index() {
        let ticks = [
            tick("c", "99", 1000),
            tick("a", "100", 1000),
            tick("b", "101", 1000),
        ];
        let fwd = agg(&ticks);
        let mut rev = ticks.to_vec();
        rev.reverse();
        let rev = agg(&rev);
        assert_eq!(fwd.compute("BTCUSDT", 1200), rev.compute("BTCUSDT", 1200));
    }
}
