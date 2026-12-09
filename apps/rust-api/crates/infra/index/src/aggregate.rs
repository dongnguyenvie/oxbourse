//! The pure index computation (MKD-2, MKD-3): no clock, no I/O, ordered maps only, so the same
//! ticks and times give the same index on every run (EXC-22).

use std::collections::BTreeMap;

use oxb_infra_feeds::Tick;
use rust_decimal::Decimal;

use crate::{IndexConfig, IndexTick, OUTLIER_MIN_SOURCES, SourcePrice, SourceStatus};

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
    /// The index tick, or `None` when no fresh source is left (MKD-2: not published).
    pub tick: Option<IndexTick>,
    /// The sources excluded as outliers at this tick (MKD-3), for the metric.
    pub outliers: Vec<String>,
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
    pub fn config(&self) -> IndexConfig {
        self.cfg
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

    /// The index of `symbol` at `at_ms` (MKD-2, MKD-3):
    /// 1. a source whose price is older than `stale_ms` at `at_ms` is stale;
    /// 2. with at least [`OUTLIER_MIN_SOURCES`] fresh sources, one more than `outlier_bps` from
    ///    the median of the other fresh ones is an outlier;
    /// 3. the index is the median of the rest (the mean of the middle two for an even count),
    ///    `degraded` when one source is left, absent when none is.
    #[must_use]
    pub fn compute(&self, symbol: &str, at_ms: i64) -> Computed {
        let empty = BTreeMap::new();
        let book = self.books.get(symbol).unwrap_or(&empty);
        let fresh: Vec<(&String, &Latest)> = book
            .iter()
            .filter(|(_, l)| at_ms.saturating_sub(l.ts_ms) <= self.cfg.stale_ms)
            .collect();
        let mut outliers = Vec::new();
        if fresh.len() >= OUTLIER_MIN_SOURCES {
            for (i, (source, l)) in fresh.iter().enumerate() {
                let others: Vec<Decimal> = fresh
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, (_, o))| o.price)
                    .collect();
                if let Some(m) = median(others)
                    && is_outlier(l.price, m, self.cfg.outlier_bps)
                {
                    outliers.push((*source).clone());
                }
            }
        }
        let used: Vec<Decimal> = fresh
            .iter()
            .filter(|(s, _)| !outliers.contains(*s))
            .map(|(_, l)| l.price)
            .collect();
        let used_count = used.len();
        let tick = median(used).map(|price| IndexTick {
            id: IndexTick::event_id(symbol, at_ms),
            symbol: symbol.to_owned(),
            at_ms,
            price: price.normalize(),
            degraded: used_count == 1,
            sources: book
                .iter()
                .map(|(source, l)| SourcePrice {
                    source: source.clone(),
                    price: l.price,
                    ts_ms: l.ts_ms,
                    status: if at_ms.saturating_sub(l.ts_ms) > self.cfg.stale_ms {
                        SourceStatus::Stale
                    } else if outliers.contains(source) {
                        SourceStatus::Outlier
                    } else {
                        SourceStatus::Used
                    },
                })
                .collect(),
        });
        Computed {
            symbol: symbol.to_owned(),
            tick,
            outliers,
        }
    }
}

/// The median of `values`: the middle one, or the mean of the middle two; `None` when empty.
fn median(mut values: Vec<Decimal>) -> Option<Decimal> {
    values.sort_unstable();
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => values.get(n / 2).copied(),
        _ => {
            let a = values.get(n / 2 - 1)?;
            let b = values.get(n / 2)?;
            Some((a + b) / Decimal::TWO)
        }
    }
}

/// Whether `price` is more than `bps` basis points from `reference`.
fn is_outlier(price: Decimal, reference: Decimal, bps: u32) -> bool {
    if reference <= Decimal::ZERO {
        return true;
    }
    (price - reference).abs() * Decimal::from(10_000u32) > Decimal::from(bps) * reference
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
