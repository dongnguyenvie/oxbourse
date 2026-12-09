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
mod tests {
    #[test]
    #[ignore = "test ticket OXB-4.9: median of 3, mean of 2, degraded on 1, absent on 0"]
    fn median_and_degraded() {}

    #[test]
    #[ignore = "test ticket OXB-4.9: a source over INDEX_OUTLIER_BPS from the others is excluded"]
    fn outlier_excluded() {}

    #[test]
    #[ignore = "test ticket OXB-4.9: a price older than INDEX_STALE_MS is stale"]
    fn stale_source() {}
}
