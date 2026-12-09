//! A spot market and its filters (SPT-3, SPT-10, SPT-11): decimals on the wire, ticks and lots in
//! the engine, minor units in the ledger.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use uuid::Uuid;

use super::engine::{BPS_DENOM, MarketSpec};

/// `trading` takes orders; `halted` takes cancels only (SPT-9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketStatus {
    /// Orders and cancels.
    Trading,
    /// Cancels only.
    Halted,
}

impl MarketStatus {
    /// The stored value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trading => "trading",
            Self::Halted => "halted",
        }
    }

    /// The stored value read back; anything else is halted.
    pub fn parse(s: &str) -> Self {
        if s == "trading" {
            Self::Trading
        } else {
            Self::Halted
        }
    }
}

/// One spot market (SPT-10).
#[derive(Debug, Clone, PartialEq)]
pub struct Market {
    pub symbol: String,
    pub base_asset_id: Uuid,
    pub quote_asset_id: Uuid,
    pub base_scale: u32,
    pub quote_scale: u32,
    /// Price step, quote per one base unit (`PRICE_FILTER.tickSize`).
    pub tick_size: Decimal,
    /// Size step, base units (`LOT_SIZE.stepSize`).
    pub step_size: Decimal,
    /// Least `price × quantity`, quote units (`NOTIONAL.minNotional`).
    pub min_notional: Decimal,
    /// `PRICE_BAND_BPS`: a limit price within this of the reference price (`PERCENT_PRICE`).
    pub price_band_bps: u32,
    pub maker_fee_bps: u32,
    pub taker_fee_bps: u32,
    pub market_max_slippage_bps: u32,
    pub status: MarketStatus,
    /// The last trade price: the reference of the price band (SPT-3).
    pub last_price: Option<Decimal>,
}

/// Why a market's sizes do not make engine units (SPT-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnitError {
    /// `step_size × 10^base_scale` or `tick_size × step_size × 10^quote_scale` is not a whole
    /// number ≥ 1.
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
    /// The engine spec of the market (SPT-1, SPT-6, SPT-10): one lot is `step_size` base, one tick
    /// `tick_size` quote per base, so a lot at one tick is `tick_size × step_size` quote.
    ///
    /// # Errors
    /// [`UnitError::NotWhole`] when a unit is not a whole number of minor units.
    pub fn spec(&self) -> Result<MarketSpec, UnitError> {
        let base = pow10(self.base_scale).ok_or(UnitError::NotWhole)?;
        let quote = pow10(self.quote_scale).ok_or(UnitError::NotWhole)?;
        let base_per_lot = self
            .step_size
            .checked_mul(base)
            .and_then(|d| whole(d.normalize()))
            .ok_or(UnitError::NotWhole)?;
        let quote_per_tick_lot = self
            .tick_size
            .checked_mul(self.step_size)
            .and_then(|d| d.checked_mul(quote))
            .and_then(|d| whole(d.normalize()))
            .ok_or(UnitError::NotWhole)?;
        Ok(MarketSpec {
            base_per_lot,
            quote_per_tick_lot,
            maker_fee_bps: self.maker_fee_bps,
            taker_fee_bps: self.taker_fee_bps,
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

    /// `minor` units of an asset of `scale` as a decimal of whole units.
    pub fn units(minor: u128, scale: u32) -> Decimal {
        i128::try_from(minor)
            .ok()
            .and_then(|m| Decimal::try_from_i128_with_scale(m, scale).ok())
            .map_or(Decimal::MAX, |d| d.normalize())
    }

    /// Whole quote minor units of a quote decimal, if it has at most `quote_scale` decimals.
    pub fn quote_minor(&self, amount: Decimal) -> Option<u128> {
        let q = amount.checked_mul(pow10(self.quote_scale)?)?.normalize();
        if q.fract() != Decimal::ZERO || q.is_sign_negative() {
            return None;
        }
        whole(q)
    }

    /// Ticks of a limit price (SPT-3 `INVALID_TICK`).
    pub fn ticks(&self, price: Decimal) -> Option<u64> {
        steps(price, self.tick_size)
    }

    /// Lots of a quantity (SPT-3 `INVALID_LOT`).
    pub fn lots(&self, quantity: Decimal) -> Option<u64> {
        steps(quantity, self.step_size)
    }

    /// Whether `price` is within the band of the reference price; true without a reference
    /// (SPT-3 `PRICE_BAND`).
    pub fn in_band(&self, price: Decimal) -> bool {
        let Some(reference) = self.last_price else {
            return true;
        };
        let band =
            reference.saturating_mul(Decimal::from(self.price_band_bps)) / Decimal::from(BPS_DENOM);
        price >= reference.saturating_sub(band) && price <= reference.saturating_add(band)
    }

    /// The highest price a `MARKET` buy by quantity may reach (SPT-11): the reference price plus
    /// the band and the slippage cap, rounded up to a tick; `None` without a reference.
    pub fn market_buy_cap(&self, spec: &MarketSpec) -> Option<u64> {
        let reference = self.last_price?;
        let denom = Decimal::from(BPS_DENOM);
        let up = |bps: u32| (denom + Decimal::from(bps)) / denom;
        let cap = reference
            .checked_mul(up(self.price_band_bps))?
            .checked_mul(up(spec.market_max_slippage_bps))?;
        cap.checked_div(self.tick_size)?.ceil().to_u64()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: market units and filters (SPT-3, SPT-10, SPT-11)"]
    fn market_units_and_filters() {}
}
