//! A perp market and its filters (FUT-1, FUT-11): decimals on the wire, ticks and lots in the
//! engine, settle minor units in the ledger.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use uuid::Uuid;

use super::engine::{BPS_DENOM, MarketSpec};
use super::order::Side;

/// `trading` takes every order; `reduce_only` takes orders that only reduce a position (RSK-22);
/// `halted` takes cancels only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketStatus {
    Trading,
    ReduceOnly,
    Halted,
}

impl MarketStatus {
    /// The stored value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trading => "trading",
            Self::ReduceOnly => "reduce_only",
            Self::Halted => "halted",
        }
    }

    /// The stored value read back; anything unknown is halted.
    pub fn parse(s: &str) -> Self {
        match s {
            "trading" => Self::Trading,
            "reduce_only" => Self::ReduceOnly,
            _ => Self::Halted,
        }
    }
}

/// One perp market (FUT-1, FUT-11).
#[derive(Debug, Clone, PartialEq)]
pub struct Market {
    pub symbol: String,
    /// The base asset code of the contract (one contract = one base unit, FUT-1).
    pub base_code: String,
    pub settle_asset_id: Uuid,
    /// The settle asset code (`USDT`): names its insurance fund (RSK-21).
    pub settle_code: String,
    pub settle_scale: u32,
    /// Price step, settle per one base unit.
    pub tick_size: Decimal,
    /// Size step, base units.
    pub step_size: Decimal,
    /// Least `price × quantity`, settle units.
    pub min_notional: Decimal,
    pub price_band_bps: u32,
    pub maker_fee_bps: u32,
    pub taker_fee_bps: u32,
    pub market_max_slippage_bps: u32,
    /// Max leverage of the v1 single bracket (RSK-6).
    pub max_leverage: u32,
    /// Maintenance margin rate of the v1 single bracket, bps (RSK-3).
    pub mmr_bps: u32,
    pub status: MarketStatus,
    /// The last trade price.
    pub last_price: Option<Decimal>,
}

/// Why a market's sizes do not make engine units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnitError {
    /// `tick_size × step_size × 10^settle_scale` is not a whole number ≥ 1.
    #[error("the market's tick and step sizes do not make whole minor units")]
    NotWhole,
}

/// `10^scale` as a decimal.
fn pow10(scale: u32) -> Option<Decimal> {
    let mut d = Decimal::ONE;
    for _ in 0..scale {
        d = d.checked_mul(Decimal::TEN)?;
    }
    Some(d)
}

/// A decimal that is a whole number ≥ 1, as `u128`.
fn whole(d: Decimal) -> Option<u128> {
    if d < Decimal::ONE || d.fract() != Decimal::ZERO {
        return None;
    }
    d.to_u128()
}

/// `value / step` when it is a whole number ≥ 1 that fits `u64`.
fn steps(value: Decimal, step: Decimal) -> Option<u64> {
    let q = value.checked_div(step)?;
    let n = whole(q.normalize())?;
    u64::try_from(n).ok()
}

impl Market {
    /// The engine spec of the market: one lot is `step_size` base, one tick `tick_size` settle per
    /// base, so a lot at one tick is `tick_size × step_size` settle (FUT-1).
    ///
    /// # Errors
    /// [`UnitError::NotWhole`].
    pub fn spec(&self) -> Result<MarketSpec, UnitError> {
        let settle = pow10(self.settle_scale).ok_or(UnitError::NotWhole)?;
        let quote_per_tick_lot = self
            .tick_size
            .checked_mul(self.step_size)
            .and_then(|d| d.checked_mul(settle))
            .and_then(|d| whole(d.normalize()))
            .ok_or(UnitError::NotWhole)?;
        Ok(MarketSpec {
            quote_per_tick_lot,
            market_max_slippage_bps: self.market_max_slippage_bps,
        })
    }

    /// The price of `ticks`.
    pub fn price(&self, ticks: u64) -> Decimal {
        Decimal::from(ticks)
            .saturating_mul(self.tick_size)
            .normalize()
    }

    /// The quantity of `lots`.
    pub fn quantity(&self, lots: u64) -> Decimal {
        Decimal::from(lots)
            .saturating_mul(self.step_size)
            .normalize()
    }

    /// Signed settle `minor` units as a decimal of whole units.
    pub fn amount(&self, minor: i128) -> Decimal {
        Decimal::try_from_i128_with_scale(minor, self.settle_scale)
            .map_or(Decimal::MAX, |d| d.normalize())
    }

    /// Whole settle minor units of a positive decimal, if it has at most `settle_scale` decimals.
    pub fn minor(&self, amount: Decimal) -> Option<i128> {
        let q = amount.checked_mul(pow10(self.settle_scale)?)?.normalize();
        if q.fract() != Decimal::ZERO || q <= Decimal::ZERO {
            return None;
        }
        q.to_i128()
    }

    /// Ticks of a price.
    pub fn ticks(&self, price: Decimal) -> Option<u64> {
        steps(price, self.tick_size)
    }

    /// Lots of a quantity.
    pub fn lots(&self, quantity: Decimal) -> Option<u64> {
        steps(quantity, self.step_size)
    }

    /// Whether `price` is within the band of `reference`; true without one.
    pub fn in_band(&self, price: Decimal, reference: Option<Decimal>) -> bool {
        let Some(reference) = reference else {
            return true;
        };
        let band =
            reference.saturating_mul(Decimal::from(self.price_band_bps)) / Decimal::from(BPS_DENOM);
        price >= reference.saturating_sub(band) && price <= reference.saturating_add(band)
    }

    /// The worst price a market order may fill at (FUT-12): the reference moved by the band and
    /// the slippage cap against the order, rounded against it to a tick (a buy up, a sell down,
    /// at least one tick).
    pub fn market_cap(&self, side: Side, reference: Decimal) -> Option<u64> {
        let denom = Decimal::from(BPS_DENOM);
        let band = Decimal::from(self.price_band_bps);
        let slip = Decimal::from(self.market_max_slippage_bps);
        let ticks = match side {
            Side::Buy => reference
                .checked_mul((denom + band) / denom)?
                .checked_mul((denom + slip) / denom)?
                .checked_div(self.tick_size)?
                .ceil(),
            Side::Sell => reference
                .checked_mul((denom - band).max(Decimal::ZERO) / denom)?
                .checked_mul((denom - slip).max(Decimal::ZERO) / denom)?
                .checked_div(self.tick_size)?
                .floor()
                .max(Decimal::ONE),
        };
        ticks.to_u64()
    }

    /// The member's leverage before one is set (FUT-15).
    pub fn default_leverage(&self) -> u32 {
        super::DEFAULT_LEVERAGE.min(self.max_leverage).max(1)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: perp market units, band and market caps (FUT-1, FUT-11, FUT-12)"]
    fn market_units_and_caps() {}
}
