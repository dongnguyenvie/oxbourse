//! Funding of a perp symbol: the premium index sampled each minute, the 8 h rate and the payments
//! between longs and shorts (RSK-30, RSK-31, RSK-33).
//!
//! Pure and integer: a rate is a count of [`RATE_SCALE`] parts (10⁻⁸, so `10_000` is 0.01 %), every
//! division truncates toward zero except a payment, which rounds against the payer (EXC-11). The
//! same mark ticks and positions give the same rate and payments on a replay (RSK-23, EXC-22).

use oxb_engine_matching::{Lots, MemberId, Ticks};
use oxb_kernel_money::Amount;

use crate::{ContractUnits, Direction, Isolated, RiskError};

/// Parts of one in a [`FundingRate`] and a premium sample: 10⁻⁸.
pub const RATE_SCALE: i128 = 100_000_000;
/// Default `FUNDING_INTERVAL_MS`: funding every 8 h at 00:00, 08:00, 16:00 UTC (RSK-30).
pub const FUNDING_INTERVAL_MS: i64 = 8 * 60 * 60 * 1_000;
/// Default `FUNDING_SAMPLE_MS`: one premium sample per minute (RSK-30).
pub const FUNDING_SAMPLE_MS: i64 = 60_000;
/// Default `FUNDING_INTEREST`: 0.01 % per interval, in [`RATE_SCALE`] parts (RSK-30).
pub const FUNDING_INTEREST: i128 = 10_000;
/// Default `FUNDING_INTEREST_CLAMP`: interest − premium is clamped to ± 0.05 % (RSK-30).
pub const FUNDING_INTEREST_CLAMP: i128 = 50_000;
/// Default `FUNDING_RATE_CAP`: the rate is clamped to ± 0.75 % (RSK-30).
pub const FUNDING_RATE_CAP: i128 = 750_000;

/// Why a funding call was refused; the state is unchanged after an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FundingError {
    /// A config whose sample step is not positive or does not divide the interval, or with a
    /// negative interest clamp or rate cap.
    #[error("invalid funding config")]
    InvalidConfig,
    /// A funding time that is not a multiple of the interval, or not the one the sampler waits
    /// for.
    #[error("funding time {at_ms} is not the next one, {next_ms}")]
    WrongFundingTime {
        /// The refused time.
        at_ms: i64,
        /// The funding time the sampler waits for.
        next_ms: i64,
    },
    /// A sample at or before the previous one.
    #[error("premium sample {at_ms} is not after {last_ms}")]
    OutOfOrder {
        /// The refused sample.
        at_ms: i64,
        /// The last sample taken.
        last_ms: i64,
    },
    /// A risk value failed (a zero price, an overflow).
    #[error("funding: {0}")]
    Risk(#[from] RiskError),
}

/// A funding rate or premium, in [`RATE_SCALE`] parts: positive when the mark is above the index,
/// and then longs pay shorts (RSK-31).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FundingRate(pub i128);

impl FundingRate {
    /// Zero.
    pub const ZERO: Self = Self(0);

    /// The direction that pays at this rate, `None` at zero (RSK-31).
    pub const fn payer(self) -> Option<Direction> {
        if self.0 > 0 {
            Some(Direction::Long)
        } else if self.0 < 0 {
            Some(Direction::Short)
        } else {
            None
        }
    }
}

/// The settings of funding (RSK-30).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FundingConfig {
    interval_ms: i64,
    sample_ms: i64,
    interest: i128,
    interest_clamp: i128,
    rate_cap: i128,
}

impl Default for FundingConfig {
    fn default() -> Self {
        Self {
            interval_ms: FUNDING_INTERVAL_MS,
            sample_ms: FUNDING_SAMPLE_MS,
            interest: FUNDING_INTEREST,
            interest_clamp: FUNDING_INTEREST_CLAMP,
            rate_cap: FUNDING_RATE_CAP,
        }
    }
}

impl FundingConfig {
    /// A checked config: `sample_ms` > 0 divides `interval_ms`, `interest_clamp` and `rate_cap`
    /// are not negative. Rates are [`RATE_SCALE`] parts.
    ///
    /// # Errors
    /// [`FundingError::InvalidConfig`].
    pub fn new(
        interval_ms: i64,
        sample_ms: i64,
        interest: i128,
        interest_clamp: i128,
        rate_cap: i128,
    ) -> Result<Self, FundingError> {
        if sample_ms <= 0
            || interval_ms < sample_ms
            || interval_ms % sample_ms != 0
            || interest_clamp < 0
            || rate_cap < 0
        {
            return Err(FundingError::InvalidConfig);
        }
        Ok(Self {
            interval_ms,
            sample_ms,
            interest,
            interest_clamp,
            rate_cap,
        })
    }

    /// `FUNDING_INTERVAL_MS`.
    pub const fn interval_ms(self) -> i64 {
        self.interval_ms
    }

    /// `FUNDING_SAMPLE_MS`.
    pub const fn sample_ms(self) -> i64 {
        self.sample_ms
    }

    /// True when `at_ms` is a funding time (a multiple of the interval from the UTC epoch).
    pub const fn is_funding_time(self, at_ms: i64) -> bool {
        at_ms % self.interval_ms == 0
    }

    /// True when `at_ms` is a sample time (a multiple of the sample step from the UTC epoch).
    pub const fn is_sample_time(self, at_ms: i64) -> bool {
        at_ms % self.sample_ms == 0
    }

    /// The first funding time strictly after `at_ms`.
    pub fn next_funding_after(self, at_ms: i64) -> i64 {
        at_ms
            .div_euclid(self.interval_ms)
            .saturating_add(1)
            .saturating_mul(self.interval_ms)
    }

    /// The rate of an average premium `p` (RSK-30): `clamp(p + clamp(interest − p, ± clamp),
    /// ± cap)`.
    pub fn rate(self, premium: FundingRate) -> FundingRate {
        let p = premium.0;
        let adj = self
            .interest
            .saturating_sub(p)
            .clamp(-self.interest_clamp, self.interest_clamp);
        FundingRate(p.saturating_add(adj).clamp(-self.rate_cap, self.rate_cap))
    }
}

/// The premium of one sample (RSK-30): `(mark − index) / index` in [`RATE_SCALE`] parts,
/// truncated toward zero.
///
/// # Errors
/// [`RiskError::ZeroPrice`] for a zero index, [`RiskError::Overflow`].
pub fn premium(mark: Ticks, index: Ticks) -> Result<FundingRate, RiskError> {
    if index.0 == 0 {
        return Err(RiskError::ZeroPrice);
    }
    i128::from(mark.0)
        .checked_sub(i128::from(index.0))
        .and_then(|d| d.checked_mul(RATE_SCALE))
        .and_then(|d| d.checked_div(i128::from(index.0)))
        .map(FundingRate)
        .ok_or(RiskError::Overflow)
}

/// The premium samples of the open interval of one symbol, from the last funding time (included)
/// to the next (excluded) (RSK-30).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PremiumSampler {
    config: FundingConfig,
    next_funding_ms: i64,
    sum: i128,
    count: u32,
    last_sample_ms: Option<i64>,
}

/// What a closed interval gives: the average premium and the rate, or nothing when no sample was
/// taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntervalRate {
    /// The funding time that closed the interval.
    pub funding_ms: i64,
    /// Samples taken.
    pub samples: u32,
    /// The average premium, `None` without a sample.
    pub premium: Option<FundingRate>,
    /// The rate of that premium, `None` without a sample.
    pub rate: Option<FundingRate>,
}

impl PremiumSampler {
    /// An empty interval that ends at `next_funding_ms`, a funding time.
    ///
    /// # Errors
    /// [`FundingError::WrongFundingTime`] when it is not one.
    pub fn new(config: FundingConfig, next_funding_ms: i64) -> Result<Self, FundingError> {
        Self::restore(config, next_funding_ms, 0, 0, None)
    }

    /// An interval restored from its stored state (a replay of the mark log rebuilds it too).
    ///
    /// # Errors
    /// [`FundingError::WrongFundingTime`] when `next_funding_ms` is not a funding time.
    pub fn restore(
        config: FundingConfig,
        next_funding_ms: i64,
        sum: i128,
        count: u32,
        last_sample_ms: Option<i64>,
    ) -> Result<Self, FundingError> {
        if !config.is_funding_time(next_funding_ms) {
            return Err(FundingError::WrongFundingTime {
                at_ms: next_funding_ms,
                next_ms: config.next_funding_after(next_funding_ms),
            });
        }
        Ok(Self {
            config,
            next_funding_ms,
            sum,
            count,
            last_sample_ms,
        })
    }

    /// The config.
    pub const fn config(&self) -> FundingConfig {
        self.config
    }

    /// The funding time that ends the open interval.
    pub const fn next_funding_ms(&self) -> i64 {
        self.next_funding_ms
    }

    /// Samples taken in the open interval.
    pub const fn samples(&self) -> u32 {
        self.count
    }

    /// The sum of the samples, [`RATE_SCALE`] parts.
    pub const fn sum(&self) -> i128 {
        self.sum
    }

    /// Takes the premium of the mark tick at `at_ms` when `at_ms` is a sample time inside the open
    /// interval; returns whether it was taken. A time outside the interval or between sample
    /// times is ignored.
    ///
    /// # Errors
    /// [`FundingError::OutOfOrder`] for a time at or before the last sample,
    /// [`FundingError::Risk`] for a zero index or an overflow; the sampler is unchanged.
    pub fn sample(&mut self, at_ms: i64, mark: Ticks, index: Ticks) -> Result<bool, FundingError> {
        if let Some(last_ms) = self.last_sample_ms
            && at_ms <= last_ms
        {
            return Err(FundingError::OutOfOrder { at_ms, last_ms });
        }
        let start = self.next_funding_ms.saturating_sub(self.config.interval_ms);
        if !self.config.is_sample_time(at_ms) || at_ms < start || at_ms >= self.next_funding_ms {
            return Ok(false);
        }
        let p = premium(mark, index)?;
        let sum = self.sum.checked_add(p.0).ok_or(RiskError::Overflow)?;
        let count = self.count.checked_add(1).ok_or(RiskError::Overflow)?;
        self.sum = sum;
        self.count = count;
        self.last_sample_ms = Some(at_ms);
        Ok(true)
    }

    /// The average premium so far, truncated toward zero; `None` without a sample.
    pub fn average(&self) -> Option<FundingRate> {
        (self.count > 0).then(|| FundingRate(self.sum / i128::from(self.count)))
    }

    /// The rate the open interval would pay now (RSK-32's next-rate estimate); `None` without a
    /// sample.
    pub fn estimate(&self) -> Option<FundingRate> {
        self.average().map(|p| self.config.rate(p))
    }

    /// Closes the interval at `funding_ms` and opens the next one: the average premium and rate of
    /// the samples taken (RSK-30).
    ///
    /// # Errors
    /// [`FundingError::WrongFundingTime`] when `funding_ms` is not the funding time the interval
    /// ends at; the sampler is unchanged.
    pub fn close(&mut self, funding_ms: i64) -> Result<IntervalRate, FundingError> {
        if funding_ms != self.next_funding_ms {
            return Err(FundingError::WrongFundingTime {
                at_ms: funding_ms,
                next_ms: self.next_funding_ms,
            });
        }
        let premium = self.average();
        let out = IntervalRate {
            funding_ms,
            samples: self.count,
            premium,
            rate: premium.map(|p| self.config.rate(p)),
        };
        self.next_funding_ms = funding_ms.saturating_add(self.config.interval_ms);
        self.sum = 0;
        self.count = 0;
        Ok(out)
    }
}

/// One position's funding payment (RSK-31).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FundingPayment {
    /// The member; the position id in one-way mode (one position per member and symbol, FUT-2).
    pub member: MemberId,
    /// The position's direction.
    pub direction: Direction,
    /// The position's size.
    pub size: Lots,
    /// The notional at the funding mark: `size × mark × quote_per_tick_lot`.
    pub notional: Amount,
    /// What the rate asks: `⌈notional × |rate|⌉` for a payer, `⌊notional × |rate|⌋` for a
    /// receiver (EXC-11), in settle minor units, not signed.
    pub due: Amount,
    /// What moves, signed: negative a payment out of the position's margin (at most that margin),
    /// positive a receipt into it. The risk service adds it to the isolated margin.
    pub amount: Amount,
}

/// The payments of every open position of a symbol at the funding mark and rate (RSK-31): the
/// payers (longs at a positive rate, shorts at a negative one) pay `⌈notional × |rate|⌉` out of
/// their isolated margin, at most the margin; the receivers get `⌊notional × |rate|⌋`. Positions
/// come in the caller's order (member order from a [`PositionBook`](crate::PositionBook)); flat
/// positions and zero amounts give no payment; a zero rate gives none.
///
/// # Errors
/// [`RiskError::ZeroPrice`] for a zero mark, [`RiskError::Overflow`].
pub fn funding_payments(
    units: ContractUnits,
    mark: Ticks,
    rate: FundingRate,
    positions: impl IntoIterator<Item = (MemberId, Isolated)>,
) -> Result<Vec<FundingPayment>, RiskError> {
    if mark.0 == 0 {
        return Err(RiskError::ZeroPrice);
    }
    let Some(payer) = rate.payer() else {
        return Ok(Vec::new());
    };
    let abs = rate.0.checked_abs().ok_or(RiskError::Overflow)?;
    let mut out = Vec::new();
    for (member, iso) in positions {
        let Some(direction) = iso.position.direction() else {
            continue;
        };
        let size = iso.position.size();
        let notional = iso.position.notional(units, mark)?;
        let raw = notional
            .minor()
            .checked_mul(abs)
            .ok_or(RiskError::Overflow)?;
        let (due, amount) = if direction == payer {
            let due = ceil_div(raw, RATE_SCALE);
            let paid = due.min(iso.margin.minor().max(0));
            (due, paid.checked_neg().ok_or(RiskError::Overflow)?)
        } else {
            let due = raw / RATE_SCALE;
            (due, due)
        };
        if amount == 0 {
            continue;
        }
        out.push(FundingPayment {
            member,
            direction,
            size,
            notional,
            due: Amount::from_minor(due),
            amount: Amount::from_minor(amount),
        });
    }
    Ok(out)
}

/// What the insurance fund takes from a funding time (RSK-31): `−Σ amounts`. Positive is the
/// rounding left by the payers; negative is what the fund covers when a payer's margin fell short.
///
/// # Errors
/// [`RiskError::Overflow`].
pub fn funding_residual(payments: &[FundingPayment]) -> Result<Amount, RiskError> {
    let mut sum: i128 = 0;
    for p in payments {
        sum = sum
            .checked_add(p.amount.minor())
            .ok_or(RiskError::Overflow)?;
    }
    sum.checked_neg()
        .map(Amount::from_minor)
        .ok_or(RiskError::Overflow)
}

impl Isolated {
    /// Applies a funding payment's signed amount to the margin (RSK-31): a payment never takes
    /// the margin below zero ([`funding_payments`] caps it).
    ///
    /// # Errors
    /// [`RiskError::NoPosition`] on a flat position, [`RiskError::InsufficientMargin`] when the
    /// margin would go negative, [`RiskError::Overflow`]; the margin is unchanged.
    pub fn apply_funding(&mut self, amount: Amount) -> Result<(), RiskError> {
        if self.position.is_flat() {
            return Err(RiskError::NoPosition);
        }
        let margin = self
            .margin
            .minor()
            .checked_add(amount.minor())
            .ok_or(RiskError::Overflow)?;
        if margin < 0 {
            return Err(RiskError::InsufficientMargin);
        }
        self.margin = Amount::from_minor(margin);
        Ok(())
    }
}

/// `⌈n / d⌉` for `n ≥ 0`, `d > 0`.
const fn ceil_div(n: i128, d: i128) -> i128 {
    let q = n / d;
    if n % d == 0 { q } else { q + 1 }
}
