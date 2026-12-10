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
    use super::*;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    /// BTC/USDT with 8 and 6 decimals, tick 0.01, step 0.0001, a 10 % band.
    fn market() -> Market {
        Market {
            symbol: "BTCUSDT".into(),
            base_asset_id: Uuid::nil(),
            quote_asset_id: Uuid::nil(),
            base_scale: 8,
            quote_scale: 6,
            tick_size: d("0.01"),
            step_size: d("0.0001"),
            min_notional: d("5"),
            price_band_bps: 1_000,
            maker_fee_bps: 10,
            taker_fee_bps: 20,
            market_max_slippage_bps: 500,
            status: MarketStatus::Trading,
            last_price: Some(d("100")),
        }
    }

    #[test]
    fn market_units_and_filters() {
        let m = market();
        // SPT-10: one lot is 0.0001 BTC = 10 000 sat, a lot at one tick 0.000001 USDT = 1 minor
        let spec = m.spec().unwrap();
        assert_eq!((spec.base_per_lot, spec.quote_per_tick_lot), (10_000, 1));
        let mut coarse = market();
        coarse.quote_scale = 2;
        assert_eq!(
            coarse.spec(),
            Err(UnitError::NotWhole),
            "less than one minor unit"
        );
        // SPT-3: prices and sizes are whole ticks and lots
        assert_eq!(m.ticks(d("100.25")), Some(10_025));
        assert_eq!(m.ticks(d("100.255")), None, "INVALID_TICK");
        assert_eq!(m.ticks(d("0")), None);
        assert_eq!(m.lots(d("0.0003")), Some(3));
        assert_eq!(m.lots(d("0.00015")), None, "INVALID_LOT");
        assert_eq!(m.price(10_025), d("100.25"));
        assert_eq!(m.quantity(3), d("0.0003"));
        assert_eq!(Market::units(150_000_000, 8), d("1.5"));
        assert_eq!(m.quote_minor(d("1.5")), Some(1_500_000));
        assert_eq!(m.quote_minor(d("1.0000001")), None);
        assert_eq!(m.quote_minor(d("-1")), None);
        // SPT-3: the band is 10 % around the last price; no reference passes
        assert!(m.in_band(d("90")) && m.in_band(d("110")));
        assert!(!m.in_band(d("89.99")) && !m.in_band(d("110.01")));
        let mut fresh = market();
        fresh.last_price = None;
        assert!(fresh.in_band(d("1000000")));
        // SPT-11: a market buy reaches at most reference x (1 + band) x (1 + slippage), up to a tick
        assert_eq!(m.market_buy_cap(&spec), Some(11_550));
        assert_eq!(fresh.market_buy_cap(&spec), None);
        assert_eq!(MarketStatus::parse("trading"), MarketStatus::Trading);
        assert_eq!(MarketStatus::parse("anything"), MarketStatus::Halted);
    }
}
