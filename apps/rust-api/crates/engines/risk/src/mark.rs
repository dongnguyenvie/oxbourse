//! The mark price of a perp symbol: index + EMA of the basis, capped (RSK-1, RSK-8).
//!
//! Pure and integer: the risk service feeds one [`MarkInput`] per 250 ms grid step to a
//! [`MarkPricer`] and publishes the [`MarkPrice`] it returns. The basis EMA is held in fixed point
//! ([`EMA_SCALE`] parts of a tick) so a sub-tick basis is not lost between steps; every division
//! rounds the same way, so the same inputs give the same marks on a replay (RSK-23, EXC-22).

use oxb_engine_matching::Ticks;

/// Default `MARK_BASIS_CAP_BPS`: the basis is clamped to ± this share of the index (RSK-1).
pub const MARK_BASIS_CAP_BPS: u32 = 50;
/// Default `MARK_EMA_WINDOW_MS`: the window of the basis EMA (RSK-1).
pub const MARK_EMA_WINDOW_MS: i64 = 60_000;
/// The mark grid: one mark per symbol at every multiple of this, UTC epoch aligned (RSK-1).
pub const MARK_TICK_MS: i64 = 250;
/// Fixed-point parts of one tick in the EMA state.
pub const EMA_SCALE: i128 = 1_000_000_000;

const BPS_DENOM: i128 = 10_000;

/// Why a mark call was refused; the pricer is unchanged after an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MarkError {
    /// A config with a zero step, a window shorter than one step, or a cap of 100 % or more.
    #[error("invalid mark config")]
    InvalidConfig,
    /// An index price of zero ticks.
    #[error("index price must be above zero")]
    ZeroIndex,
    /// A step at or before the previous one.
    #[error("mark step {at_ms} is not after {last_ms}")]
    OutOfOrder {
        /// The refused step.
        at_ms: i64,
        /// The last step applied.
        last_ms: i64,
    },
    /// A value leaves the `i128` range.
    #[error("mark overflow")]
    Overflow,
}

/// The settings of the mark price (RSK-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkConfig {
    basis_cap_bps: u32,
    ema_window_ms: i64,
    tick_ms: i64,
}

impl Default for MarkConfig {
    fn default() -> Self {
        Self {
            basis_cap_bps: MARK_BASIS_CAP_BPS,
            ema_window_ms: MARK_EMA_WINDOW_MS,
            tick_ms: MARK_TICK_MS,
        }
    }
}

impl MarkConfig {
    /// A checked config: `tick_ms` > 0, `ema_window_ms` ≥ `tick_ms`, `basis_cap_bps` < 10 000.
    ///
    /// # Errors
    /// [`MarkError::InvalidConfig`].
    pub fn new(basis_cap_bps: u32, ema_window_ms: i64, tick_ms: i64) -> Result<Self, MarkError> {
        if tick_ms <= 0 || ema_window_ms < tick_ms || i128::from(basis_cap_bps) >= BPS_DENOM {
            return Err(MarkError::InvalidConfig);
        }
        Ok(Self {
            basis_cap_bps,
            ema_window_ms,
            tick_ms,
        })
    }

    /// `MARK_BASIS_CAP_BPS`.
    pub const fn basis_cap_bps(self) -> u32 {
        self.basis_cap_bps
    }

    /// `MARK_EMA_WINDOW_MS`.
    pub const fn ema_window_ms(self) -> i64 {
        self.ema_window_ms
    }

    /// The grid step, ms.
    pub const fn tick_ms(self) -> i64 {
        self.tick_ms
    }

    /// Samples in the EMA window, `N = window / step` (240 by default); the EMA weight of a new
    /// sample is `2 / (N + 1)`.
    pub const fn samples(self) -> i64 {
        self.ema_window_ms / self.tick_ms
    }
}

/// What a step knows of the market: the index and the perp book (RSK-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkInput {
    /// The index price, in the perp symbol's ticks.
    pub index: Ticks,
    /// Best bid, when the book has one.
    pub bid: Option<Ticks>,
    /// Best ask, when the book has one.
    pub ask: Option<Ticks>,
    /// Price of the last trade, when there was one.
    pub last: Option<Ticks>,
}

/// The book price a basis sample was taken from (RSK-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BasisSource {
    /// Mid of the best bid and ask.
    Mid,
    /// No two-sided book: the last trade price.
    Last,
    /// No book price at all: no sample, the EMA is held.
    None,
}

/// The mark of one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkPrice {
    /// The mark price: index + capped EMA basis, truncated toward the index to a whole tick.
    pub mark: Ticks,
    /// The index it was computed on.
    pub index: Ticks,
    /// `mark − index`, ticks (within ± the cap).
    pub basis: i64,
    /// The basis EMA after this step, in [`EMA_SCALE`] parts of a tick, before the output cap.
    pub basis_ema: i128,
    /// Where this step's basis sample came from.
    pub source: BasisSource,
}

/// The mark price state of one symbol: the basis EMA and the last step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkPricer {
    config: MarkConfig,
    ema: Option<i128>,
    last_ms: Option<i64>,
}

impl MarkPricer {
    /// A pricer with no history: the first sample seeds the EMA.
    pub const fn new(config: MarkConfig) -> Self {
        Self {
            config,
            ema: None,
            last_ms: None,
        }
    }

    /// A pricer restored from a recorded EMA (`basis_ema` of the last [`MarkPrice`]) and step.
    pub const fn restore(
        config: MarkConfig,
        basis_ema: Option<i128>,
        last_ms: Option<i64>,
    ) -> Self {
        Self {
            config,
            ema: match basis_ema {
                Some(0) => None,
                other => other,
            },
            last_ms,
        }
    }

    /// The config.
    pub const fn config(&self) -> MarkConfig {
        self.config
    }

    /// The basis EMA, `None` before the first sample.
    pub const fn basis_ema(&self) -> Option<i128> {
        self.ema
    }

    /// The last step applied.
    pub const fn last_ms(&self) -> Option<i64> {
        self.last_ms
    }

    /// Applies the grid step `at_ms` and returns its mark (RSK-1, RSK-8):
    ///
    /// 1. sample: the reference is the mid of a two-sided, uncrossed book, else the last trade,
    ///    else none; the basis sample is reference − index, clamped to ± the cap;
    /// 2. EMA: the first sample seeds it, each next one moves it by `2 / (N + 1)` of the
    ///    difference (floor division); a step without a sample holds it;
    /// 3. mark: index + the EMA clamped to ± the cap of this step's index, truncated toward the
    ///    index to a whole tick, so the mark never leaves the band.
    ///
    /// The cap is `index × MARK_BASIS_CAP_BPS / 10 000`, floored.
    ///
    /// # Errors
    /// [`MarkError::ZeroIndex`], [`MarkError::OutOfOrder`], [`MarkError::Overflow`]; the pricer is
    /// unchanged.
    pub fn step(&mut self, at_ms: i64, input: MarkInput) -> Result<MarkPrice, MarkError> {
        if let Some(last_ms) = self.last_ms
            && at_ms <= last_ms
        {
            return Err(MarkError::OutOfOrder { at_ms, last_ms });
        }
        if input.index.0 == 0 {
            return Err(MarkError::ZeroIndex);
        }
        let index = i128::from(input.index.0);
        let cap = index
            .checked_mul(i128::from(self.config.basis_cap_bps))
            .and_then(|v| v.checked_mul(EMA_SCALE))
            .ok_or(MarkError::Overflow)?
            / BPS_DENOM;
        let index_s = index.checked_mul(EMA_SCALE).ok_or(MarkError::Overflow)?;

        let (source, reference) = reference(&input)?;
        let ema = match reference {
            None => self.ema,
            Some(r) => {
                let sample = r
                    .checked_sub(index_s)
                    .ok_or(MarkError::Overflow)?
                    .clamp(-cap, cap);
                // an EMA of 0 is unseeded: a mark tick records 0 before the first sample, so a
                // restart from it must behave as the straight run (RSK-8, RSK-23)
                Some(match self.ema.filter(|e| *e != 0) {
                    None => sample,
                    Some(prev) => {
                        let weight = i128::from(self.config.samples()) + 1;
                        let moved = sample
                            .checked_sub(prev)
                            .and_then(|d| d.checked_mul(2))
                            .ok_or(MarkError::Overflow)?
                            .div_euclid(weight);
                        prev.checked_add(moved).ok_or(MarkError::Overflow)?
                    }
                })
            }
        };

        // Truncation toward zero keeps |basis| ≤ cap / EMA_SCALE ticks, below the index.
        let basis_ticks = ema.unwrap_or(0).clamp(-cap, cap) / EMA_SCALE;
        let basis = i64::try_from(basis_ticks).map_err(|_| MarkError::Overflow)?;
        let mark = u64::try_from(index + basis_ticks).map_err(|_| MarkError::Overflow)?;

        self.ema = ema;
        self.last_ms = Some(at_ms);
        Ok(MarkPrice {
            mark: Ticks(mark),
            index: input.index,
            basis,
            basis_ema: ema.unwrap_or(0),
            source,
        })
    }
}

/// The book reference of a sample, in [`EMA_SCALE`] parts of a tick.
fn reference(input: &MarkInput) -> Result<(BasisSource, Option<i128>), MarkError> {
    let scaled = |t: Ticks| {
        i128::from(t.0)
            .checked_mul(EMA_SCALE)
            .ok_or(MarkError::Overflow)
    };
    match (input.bid, input.ask) {
        (Some(bid), Some(ask)) if bid.0 > 0 && bid < ask => {
            // EMA_SCALE is even, so the mid is exact.
            let sum = scaled(bid)?
                .checked_add(scaled(ask)?)
                .ok_or(MarkError::Overflow)?;
            Ok((BasisSource::Mid, Some(sum / 2)))
        }
        _ => match input.last {
            Some(last) if last.0 > 0 => Ok((BasisSource::Last, Some(scaled(last)?))),
            _ => Ok((BasisSource::None, None)),
        },
    }
}
