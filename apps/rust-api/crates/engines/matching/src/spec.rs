//! Per-symbol matching parameters and the integer money math of a fill (SPT-2, SPT-6, EXC-11).

use crate::types::{Lots, Side, Ticks};

/// Basis-point denominator: 10 000 bps = 100 %.
pub const BPS_DENOM: u32 = 10_000;
/// Default maker fee, 0.10 % (SPT-6).
pub const DEFAULT_MAKER_FEE_BPS: u32 = 10;
/// Default taker fee, 0.10 % (SPT-6).
pub const DEFAULT_TAKER_FEE_BPS: u32 = 10;
/// Default `MARKET_MAX_SLIPPAGE_BPS` (SPT-2): a market order fills no further than 5 % from the
/// best opposite price at its arrival.
pub const DEFAULT_MARKET_MAX_SLIPPAGE_BPS: u32 = 500;

/// Which asset of the symbol an amount is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Asset {
    /// The asset traded (bought or sold).
    Base,
    /// The asset prices are in.
    Quote,
}

/// Matching parameters of one symbol, set by the gateway from the market config.
///
/// Money crosses the engine boundary in each asset's minor units (EXC-10): one lot is
/// `base_per_lot` base minor units, and one lot at a price of one tick is `quote_per_tick_lot`
/// quote minor units, so a fill of `size` lots at `price` ticks moves `size × base_per_lot` base
/// and `price × size × quote_per_tick_lot` quote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolSpec {
    /// Base minor units in one lot.
    pub base_per_lot: u128,
    /// Quote minor units of one lot at a price of one tick.
    pub quote_per_tick_lot: u128,
    /// Maker fee rate in bps (SPT-6).
    pub maker_fee_bps: u32,
    /// Taker fee rate in bps (SPT-6).
    pub taker_fee_bps: u32,
    /// `MARKET_MAX_SLIPPAGE_BPS` (SPT-2).
    pub market_max_slippage_bps: u32,
}

/// Why a [`SymbolSpec`] was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SpecError {
    /// A unit is zero.
    #[error("base_per_lot and quote_per_tick_lot must be above zero")]
    ZeroUnit,
    #[error("a fee rate is above 100 %")]
    /// A fee rate is above `BPS_DENOM`.
    FeeTooHigh,
}

impl SymbolSpec {
    /// A spec with the default fees and slippage cap.
    #[must_use]
    pub fn new(base_per_lot: u128, quote_per_tick_lot: u128) -> Self {
        Self {
            base_per_lot,
            quote_per_tick_lot,
            maker_fee_bps: DEFAULT_MAKER_FEE_BPS,
            taker_fee_bps: DEFAULT_TAKER_FEE_BPS,
            market_max_slippage_bps: DEFAULT_MARKET_MAX_SLIPPAGE_BPS,
        }
    }

    /// Checks the units are non-zero and the fees at most 100 %.
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.base_per_lot == 0 || self.quote_per_tick_lot == 0 {
            return Err(SpecError::ZeroUnit);
        }
        if self.maker_fee_bps > BPS_DENOM || self.taker_fee_bps > BPS_DENOM {
            return Err(SpecError::FeeTooHigh);
        }
        Ok(())
    }

    /// Base minor units of `size` lots; `None` on overflow.
    #[must_use]
    pub fn base_amount(&self, size: Lots) -> Option<u128> {
        u128::from(size.0).checked_mul(self.base_per_lot)
    }

    /// Quote minor units of `size` lots at `price`; `None` on overflow.
    #[must_use]
    pub fn quote_amount(&self, price: Ticks, size: Lots) -> Option<u128> {
        u128::from(price.0)
            .checked_mul(u128::from(size.0))?
            .checked_mul(self.quote_per_tick_lot)
    }

    /// Quote minor units of one lot at `price`; `None` on overflow.
    #[must_use]
    pub fn quote_per_lot(&self, price: Ticks) -> Option<u128> {
        u128::from(price.0).checked_mul(self.quote_per_tick_lot)
    }

    /// True when the fee math on `amount` minor units cannot overflow (checked once at
    /// acceptance, so every fill of the order computes without overflow).
    #[must_use]
    pub fn fee_safe(amount: u128) -> bool {
        amount.checked_mul(u128::from(BPS_DENOM)).is_some()
    }

    /// The price no fill of a market order may pass: `MARKET_MAX_SLIPPAGE_BPS` from the best
    /// opposite price `best` at arrival, rounded towards `best` (a buy floors, a sell ceils).
    #[must_use]
    pub fn slippage_cap(&self, side: Side, best: Ticks) -> Ticks {
        let p = u128::from(best.0);
        let bps = u128::from(self.market_max_slippage_bps);
        let denom = u128::from(BPS_DENOM);
        let cap = match side {
            Side::Buy => p.saturating_mul(denom.saturating_add(bps)) / denom,
            Side::Sell => {
                let num = p.saturating_mul(denom.saturating_sub(bps));
                num.div_ceil(denom)
            }
        };
        Ticks(u64::try_from(cap).unwrap_or(u64::MAX))
    }
}

/// A fee: `amount` minor units of `asset`, charged to the member who received that asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fee {
    /// Asset the fee is in.
    pub asset: Asset,
    /// Fee in minor units of `asset`.
    pub amount: u128,
}

/// Fee of `bps` on `amount` minor units, rounded up against the member (EXC-11). `amount` has
/// passed [`SymbolSpec::fee_safe`]; the multiply saturates only if that was skipped.
#[must_use]
pub fn fee(amount: u128, bps: u32) -> u128 {
    let x = amount.saturating_mul(u128::from(bps));
    x.div_ceil(u128::from(BPS_DENOM))
}
