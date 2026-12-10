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
    /// already held for that source, or with a price that is not positive or too large to compute
    /// with (MKD-27), is ignored; returns whether it was kept.
    pub fn apply(&mut self, tick: &Tick) -> bool {
        if tick.price <= Decimal::ZERO || tick.price.checked_mul(BPS).is_none() {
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

/// Basis points in one.
const BPS: Decimal = Decimal::from_parts(10_000, 0, 0, false, 0);

/// The weighted median of `(price, weight)` pairs (MKD-8): sorted by price, the price where the
/// cumulative weight first reaches half the total; exactly half takes the mean of that price and
/// the next. Equal weights give the plain median. `None` when empty or weightless, or when that
/// mean is out of the decimal range (MKD-27).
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
                return price.checked_add(*next)?.checked_div(Decimal::TWO);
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
    let Some(distance) = price
        .checked_sub(reference)
        .and_then(|d| d.abs().checked_mul(BPS))
    else {
        return true;
    };
    // A limit out of the decimal range is above every distance.
    Decimal::from(bps)
        .checked_mul(reference)
        .is_some_and(|limit| distance > limit)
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

    /// MKD-27: a price the index cannot compute with is refused, never a panic.
    #[test]
    fn huge_prices_are_refused_without_a_panic() {
        let mut a = Aggregator::default();
        for source in ["a", "b", "c"] {
            assert!(!a.apply(&tick(source, "8000000000000000000000000", 1000)));
            let mut max = tick(source, "1", 1000);
            max.price = Decimal::MAX;
            assert!(!a.apply(&max));
        }
        assert!(a.compute("BTCUSDT", 1000).tick.is_none());
        // The largest accepted prices still compute, with the outlier check and the mean.
        assert!(a.apply(&tick("a", "7000000000000000000000000", 1000)));
        assert!(a.apply(&tick("b", "7000000000000000000000000", 1000)));
        assert!(a.apply(&tick("c", "1", 1000)));
        let c = a.compute("BTCUSDT", 1000);
        assert!(c.outliers.contains(&"c".to_owned()));
        // The helpers themselves do not panic either.
        assert_eq!(
            weighted_median(vec![(Decimal::MAX, 1), (Decimal::MAX, 1)]),
            None
        );
        assert!(is_outlier(Decimal::MAX, Decimal::ONE, 100));
        assert!(!is_outlier(Decimal::MAX, Decimal::MAX, u32::MAX));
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

    // OXB-12.7: weights, quorum and the circuit breaker (MKD-2, MKD-3, MKD-8, MKD-9, MKD-14).

    fn cfg_with(weights: &[(&str, u32)], quorum: usize) -> IndexConfig {
        IndexConfig {
            weights: weights.iter().map(|(s, w)| ((*s).to_owned(), *w)).collect(),
            quorum,
            ..IndexConfig::default()
        }
    }

    fn agg_cfg(cfg: IndexConfig, ticks: &[Tick]) -> Aggregator {
        let mut a = Aggregator::new(cfg);
        for t in ticks {
            assert!(a.apply(t));
        }
        a
    }

    fn status_of(c: &Computed, source: &str) -> SourceStatus {
        c.sources
            .iter()
            .find(|s| s.source == source)
            .unwrap()
            .status
    }

    /// MKD-8: weights of 1 for every source give the MKD-2/MKD-3 results unchanged.
    #[test]
    fn explicit_equal_weights_match_the_default() {
        let ticks = [
            tick("a", "100", 1000),
            tick("b", "100.2", 1000),
            tick("c", "100.4", 1000),
            tick("d", "150", 1000),
        ];
        let plain = agg(&ticks).compute("BTCUSDT", 1000);
        let weighted = agg_cfg(
            cfg_with(&[("a", 1), ("b", 1), ("c", 1), ("d", 1)], 2),
            &ticks,
        )
        .compute("BTCUSDT", 1000);
        assert_eq!(plain, weighted);
        assert_eq!(plain.tick.unwrap().price, d("100.2"));
    }

    /// MKD-8: the weighted median, with the mean of the two prices around an exact half.
    #[test]
    fn weighted_median_and_exact_half() {
        let ticks = [
            tick("a", "100", 1000),
            tick("b", "100.2", 1000),
            tick("c", "100.4", 1000),
        ];
        // Total 4, `a` reaches exactly half: the mean of 100 and the next price.
        let c = agg_cfg(cfg_with(&[("a", 2)], 2), &ticks).compute("BTCUSDT", 1000);
        assert_eq!(c.tick.unwrap().price, d("100.1"));
        // Total 5, `a` passes half: its price.
        let c = agg_cfg(cfg_with(&[("a", 3)], 2), &ticks).compute("BTCUSDT", 1000);
        assert_eq!(c.tick.unwrap().price, d("100"));
        // The heavy source last in price order.
        let c = agg_cfg(cfg_with(&[("c", 3)], 2), &ticks).compute("BTCUSDT", 1000);
        assert_eq!(c.tick.unwrap().price, d("100.4"));
        // Helper level: exact half at the last element takes it (no next price).
        assert_eq!(weighted_median(vec![(d("1"), 1)]), Some(d("1")));
        assert_eq!(
            weighted_median(vec![(d("1"), 1), (d("3"), 1)]),
            Some(d("2"))
        );
        assert_eq!(weighted_median(vec![(d("1"), 0)]), None);
        assert_eq!(weighted_median(Vec::new()), None);
    }

    /// MKD-8: the outlier check measures each source against the weighted median of the others,
    /// so a weight changes which source is excluded.
    #[test]
    fn outlier_check_uses_the_weighted_median_of_the_others() {
        let ticks = [
            tick("a", "100", 1000),
            tick("b", "100.1", 1000),
            tick("c", "101.05", 1000),
        ];
        // Equal weights: `c` is 0.9995 % from the mean of the others, inside 100 bps.
        let c = agg(&ticks).compute("BTCUSDT", 1000);
        assert!(c.outliers.is_empty());
        assert_eq!(c.tick.unwrap().price, d("100.1"));
        // `a` weighs 3: the median of the others of `c` is 100, so `c` is 1.05 % off.
        let c = agg_cfg(cfg_with(&[("a", 3)], 2), &ticks).compute("BTCUSDT", 1000);
        assert_eq!(c.outliers, vec!["c".to_owned()]);
        assert_eq!(status_of(&c, "c"), SourceStatus::Outlier);
        assert_eq!(c.tick.unwrap().price, d("100"));
    }

    /// MKD-8: a weight of 0 lists the source as `watched`, never priced, never counted.
    #[test]
    fn watched_source_is_listed_not_priced() {
        let ticks = [
            tick("a", "100", 1000),
            tick("b", "100.2", 1000),
            tick("w", "500", 1000),
            tick("old", "100", 1000),
        ];
        let cfg = cfg_with(&[("w", 0), ("old", 0)], 2);
        let c = agg_cfg(cfg, &ticks).compute("BTCUSDT", 1000);
        assert_eq!(c.fresh, 2, "watched sources are not fresh sources");
        assert!(c.outliers.is_empty(), "nor outliers");
        assert_eq!(status_of(&c, "w"), SourceStatus::Watched);
        assert_eq!(c.sources.len(), 4);
        let t = c.tick.unwrap();
        assert_eq!(t.price, d("100.1"));
        assert!(!t.degraded);
        // Watched wins over stale in the listing.
        let cfg = cfg_with(&[("w", 0)], 2);
        let c =
            agg_cfg(cfg, &[tick("w", "1", 1000), tick("a", "1", 9000)]).compute("BTCUSDT", 9000);
        assert_eq!(status_of(&c, "w"), SourceStatus::Watched);
        // Only watched sources: nothing is published.
        let cfg = cfg_with(&[("w", 0)], 2);
        assert!(
            agg_cfg(cfg, &[tick("w", "1", 1000)])
                .compute("BTCUSDT", 1000)
                .tick
                .is_none()
        );
    }

    /// MKD-9: `degraded` below the quorum, nothing with no used source, quorum 2 and 3.
    #[test]
    fn quorum_boundaries() {
        // Three fresh sources at 1000, one of them stale from 4001, two from 4101.
        let ticks = [
            tick("a", "100", 1000),
            tick("b", "100.1", 1100),
            tick("c", "100.2", 1200),
        ];
        for (quorum, at, used, degraded) in [
            (2, 1200, 3, Some(false)),
            (2, 4001, 2, Some(false)),
            (2, 4101, 1, Some(true)),
            (2, 4201, 0, None),
            (3, 1200, 3, Some(false)),
            (3, 4001, 2, Some(true)),
            (3, 4101, 1, Some(true)),
            (3, 4201, 0, None),
        ] {
            let c = agg_cfg(cfg_with(&[], quorum), &ticks).compute("BTCUSDT", at);
            assert_eq!(c.used, used, "quorum {quorum} at {at}");
            assert_eq!(
                c.tick.map(|t| t.degraded),
                degraded,
                "quorum {quorum} at {at}"
            );
        }
    }

    /// Steps one symbol through the aggregator and its breaker, recording the metrics.
    struct Sim {
        agg: Aggregator,
        breaker: Breaker,
        metrics: crate::IndexMetrics,
    }

    impl Sim {
        fn new(cfg: IndexConfig) -> Self {
            Self {
                agg: Aggregator::new(cfg),
                breaker: Breaker::new(),
                metrics: crate::IndexMetrics::new(&prometheus::Registry::new()).unwrap(),
            }
        }

        /// Every source in `prices` trades at `at`, then the grid step at `at`.
        fn step(&mut self, at: i64, prices: &[(&str, &str)]) -> BreakerStep {
            for (s, p) in prices {
                self.agg.apply(&tick(s, p, at));
            }
            let c = self.agg.compute("BTCUSDT", at);
            let outliers = c.outliers.clone();
            let b = self.breaker.step(self.agg.config(), c);
            self.metrics.record("BTCUSDT", &outliers, &b);
            b
        }

        fn ticks(&self, state: &str) -> u64 {
            self.metrics
                .ticks
                .with_label_values(&["BTCUSDT", state])
                .get()
        }

        fn trips(&self, reason: &str) -> u64 {
            self.metrics
                .breaker
                .with_label_values(&["BTCUSDT", reason])
                .get()
        }

        fn frozen_gauge(&self) -> i64 {
            self.metrics.frozen.with_label_values(&["BTCUSDT"]).get()
        }
    }

    const FOUR_AT_100: &[(&str, &str)] = &[("a", "100"), ("b", "100"), ("c", "100"), ("d", "100")];

    /// MKD-14: four sources split 2/2 leave no used source with four fresh: a disagreement trip,
    /// with its event, counter and gauge.
    #[test]
    fn disagreement_trips_on_a_two_two_split() {
        let mut sim = Sim::new(IndexConfig::default());
        let b = sim.step(1000, FOUR_AT_100);
        assert!(b.tick.is_some() && b.event.is_none() && !b.frozen);
        let b = sim.step(
            1250,
            &[("a", "100"), ("b", "100"), ("c", "110"), ("d", "110")],
        );
        assert!(b.tick.is_none());
        assert!(b.frozen);
        let ev = b.event.unwrap();
        assert_eq!(ev.breaker, BreakerAction::Tripped);
        assert_eq!(ev.reason, BreakerReason::Disagreement);
        assert_eq!(ev.id, "index.BTCUSDT.1250.breaker");
        assert_eq!(ev.at_ms, 1250);
        assert_eq!(ev.sources.len(), 4);
        assert!(ev.sources.iter().all(|s| s.status == SourceStatus::Outlier));
        assert!(sim.breaker.is_frozen("BTCUSDT"));
        assert!(!sim.breaker.is_frozen("ETHUSDT"), "per symbol");
        assert_eq!(sim.trips("disagreement"), 1);
        assert_eq!(sim.trips("jump"), 0);
        assert_eq!(sim.frozen_gauge(), 1);
        assert_eq!(sim.ticks("frozen"), 1);
        assert_eq!(sim.ticks("ok"), 1);
    }

    /// MKD-14 with quorum 3: three fresh sources and one outlier leave two used, below the
    /// quorum: a trip; with the default quorum the same prices publish.
    #[test]
    fn disagreement_with_quorum_three() {
        let prices = &[("a", "100"), ("b", "100.1"), ("c", "101.5")];
        let mut sim = Sim::new(cfg_with(&[], 3));
        let b = sim.step(1000, prices);
        assert_eq!(b.event.unwrap().reason, BreakerReason::Disagreement);
        let mut sim = Sim::new(IndexConfig::default());
        let b = sim.step(1000, prices);
        assert!(b.event.is_none());
        assert_eq!(b.tick.unwrap().price, d("100.05"));
    }

    /// MKD-14, MKD-2: too few fresh sources is degradation, never a trip.
    #[test]
    fn staleness_and_degradation_never_trip() {
        let mut sim = Sim::new(cfg_with(&[], 3));
        sim.step(1000, &[("a", "100"), ("b", "100"), ("c", "100")]);
        // Two fresh of quorum 3: degraded, published, no trip.
        let b = sim.step(4250, &[("a", "100"), ("b", "100")]);
        assert!(b.event.is_none() && !b.frozen);
        assert!(b.tick.unwrap().degraded);
        // Everything stale: nothing published, still no trip.
        let b = sim.step(9000, &[]);
        assert!(b.tick.is_none() && b.event.is_none() && !b.frozen);
        assert_eq!(sim.ticks("missing"), 1);
        assert_eq!(sim.ticks("degraded"), 1);
        assert_eq!(sim.frozen_gauge(), 0);
        // Two far apart fresh sources of quorum 2: no outlier check, no trip (MKD-3).
        let mut sim = Sim::new(IndexConfig::default());
        let b = sim.step(1000, &[("a", "100"), ("b", "200")]);
        assert!(b.event.is_none());
        assert_eq!(b.tick.unwrap().price, d("150"));
    }

    /// MKD-14: a move above `INDEX_MAX_JUMP_BPS` from the last published price trips; exactly
    /// at the limit does not.
    #[test]
    fn jump_trips_above_the_limit_only() {
        let mut sim = Sim::new(IndexConfig::default());
        sim.step(1000, FOUR_AT_100);
        // 5 % exactly: published.
        let at_limit = [("a", "105"), ("b", "105"), ("c", "105"), ("d", "105")];
        let b = sim.step(1250, &at_limit);
        assert_eq!(b.tick.unwrap().price, d("105"));
        // 5.01 % from the last published 105: a jump.
        let b = sim.step(
            1500,
            &[
                ("a", "110.2605"),
                ("b", "110.2605"),
                ("c", "110.2605"),
                ("d", "110.2605"),
            ],
        );
        assert!(b.tick.is_none());
        let ev = b.event.unwrap();
        assert_eq!(ev.reason, BreakerReason::Jump);
        assert_eq!(sim.trips("jump"), 1);
        // The jump reference is the last *published* price: a gap without index keeps it.
        let mut sim = Sim::new(IndexConfig::default());
        sim.step(1000, FOUR_AT_100);
        assert!(sim.step(9000, &[]).tick.is_none(), "all stale");
        let b = sim.step(9250, &[("a", "107"), ("b", "107"), ("c", "107")]);
        assert_eq!(b.event.unwrap().reason, BreakerReason::Jump);
    }

    const FOUR_AT_107: &[(&str, &str)] = &[("a", "107"), ("b", "107"), ("c", "107"), ("d", "107")];

    /// MKD-14 hysteresis: `INDEX_BREAKER_RESET_MS` of consecutive passing steps reset the
    /// breaker; the reset step publishes without a jump check against the price before the
    /// freeze; nothing is published while frozen.
    #[test]
    fn reset_after_the_hysteresis_window() {
        let cfg = IndexConfig::default();
        let reset_ms = cfg.breaker_reset_ms;
        let mut sim = Sim::new(cfg);
        sim.step(1000, FOUR_AT_100);
        let trip = sim.step(1250, FOUR_AT_107);
        assert_eq!(trip.event.unwrap().reason, BreakerReason::Jump);
        // The first passing step is 1500 (stable at 107 against the step before).
        let first_pass = 1500;
        let mut at = first_pass;
        while at - first_pass < reset_ms {
            let b = sim.step(at, FOUR_AT_107);
            assert!(b.tick.is_none() && b.event.is_none() && b.frozen, "at {at}");
            assert_eq!(sim.frozen_gauge(), 1);
            at += 250;
        }
        assert_eq!(at, first_pass + reset_ms);
        let b = sim.step(at, FOUR_AT_107);
        let ev = b.event.unwrap();
        assert_eq!(ev.breaker, BreakerAction::Reset);
        assert_eq!(
            ev.reason,
            BreakerReason::Jump,
            "the reason of the trip it ends"
        );
        assert_eq!(ev.id, IndexTick::event_id("BTCUSDT", at) + ".breaker");
        assert_eq!(b.tick.unwrap().price, d("107"));
        assert!(!b.frozen && !sim.breaker.is_frozen("BTCUSDT"));
        assert_eq!(sim.frozen_gauge(), 0);
        assert_eq!(sim.trips("jump"), 1, "a reset is not counted as a trip");
        // Published again from the new level: the next step is checked against 107.
        assert!(sim.step(at + 250, FOUR_AT_107).tick.is_some());
        assert_eq!(sim.ticks("frozen"), 1 + 20);
    }

    /// MKD-14: a step with no price, a disagreement or a jump while frozen restarts the count.
    #[test]
    fn failing_steps_restart_the_reset_count() {
        let restart: [&[(&str, &str)]; 3] = [
            // A jump against the step before (107 to 113).
            &[("a", "113"), ("b", "113"), ("c", "113"), ("d", "113")],
            // A 2/2 disagreement.
            &[("a", "107"), ("b", "107"), ("c", "120"), ("d", "120")],
            // Nothing fresh (no source trades; the last prices go stale over the gap below).
            &[],
        ];
        for (case, failing) in restart.iter().enumerate() {
            let mut sim = Sim::new(IndexConfig::default());
            sim.step(1000, FOUR_AT_100);
            assert!(sim.step(1250, FOUR_AT_107).frozen);
            // 4 s of passing steps, then one failing step.
            let mut at = 1500;
            while at <= 5500 {
                assert!(sim.step(at, FOUR_AT_107).frozen);
                at += 250;
            }
            let fail_at = if failing.is_empty() { 9000 } else { at };
            let b = sim.step(fail_at, failing);
            assert!(b.frozen && b.event.is_none(), "case {case}");
            // The count starts again at the next passing step: still frozen 4.75 s later, reset
            // only 5 s later. A jump case passes again at 113, the others back at 107.
            let level: &[(&str, &str)] = if case == 0 { failing } else { FOUR_AT_107 };
            let first = fail_at + 250;
            let mut at = first;
            while at - first < 5000 {
                assert!(sim.step(at, level).frozen, "case {case} at {at}");
                at += 250;
            }
            let b = sim.step(at, level);
            assert_eq!(
                b.event.map(|e| e.breaker),
                Some(BreakerAction::Reset),
                "case {case}"
            );
        }
    }

    /// The breaker is a pure function of the steps: the same steps give the same outputs.
    #[test]
    fn breaker_is_deterministic() {
        let run = || {
            let mut sim = Sim::new(IndexConfig::default());
            let mut out = Vec::new();
            for i in 0..80i64 {
                let at = 1000 + i * 250;
                let p = match i {
                    0..=9 => "100",
                    10..=11 => "108",
                    _ => "108.5",
                };
                out.push(sim.step(at, &[("a", p), ("b", p), ("c", p)]));
            }
            out
        };
        let first = run();
        assert_eq!(first, run());
        let events: Vec<_> = first.iter().filter_map(|b| b.event.clone()).collect();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].breaker, BreakerAction::Tripped);
        assert_eq!(events[1].breaker, BreakerAction::Reset);
    }
}
