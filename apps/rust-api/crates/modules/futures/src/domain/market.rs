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
    /// The risk-limit tiers, ascending by notional (RSK-6, RSK-50); empty reads as the one
    /// default bracket ([`Market::brackets`]).
    pub brackets: Vec<MarketBracket>,
    pub status: MarketStatus,
    /// The last trade price.
    pub last_price: Option<Decimal>,
}

/// One margin bracket of a market (RSK-6, RSK-50): a position whose notional at mark is at most
/// the cap (the last bracket has none) may use up to `max_leverage` and keeps `mmr_bps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketBracket {
    /// Highest notional of the bracket (inclusive), settle minor units; `None` for the last.
    pub notional_cap: Option<i128>,
    pub max_leverage: u32,
    /// Maintenance margin rate, bps.
    pub mmr_bps: u32,
}

impl MarketBracket {
    /// The one bracket of a market without a tier table: 20× and 0.5 % (FUT-1, RSK-6).
    pub const DEFAULT: Self = Self {
        notional_cap: None,
        max_leverage: 20,
        mmr_bps: 50,
    };
}

/// One row of a market's tier table as it is shown (RSK-50): the bracket, its number (1 the
/// lowest), its notional floor (the cap below, exclusive; 0 for the first) and its maintenance
/// amount, the deduction of RSK-6 that keeps the maintenance margin continuous at an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tier {
    pub number: u32,
    pub bracket: MarketBracket,
    /// Settle minor units.
    pub notional_floor: i128,
    /// `Σ cap below × MMR step`, settle minor units × 10 000 (bps not yet divided out).
    pub maintenance_amount_bps: i128,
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

    /// The market's tier table (RSK-6, RSK-50): its stored brackets, or the one default bracket
    /// when it has none.
    pub fn brackets(&self) -> Vec<MarketBracket> {
        if self.brackets.is_empty() {
            vec![MarketBracket::DEFAULT]
        } else {
            self.brackets.clone()
        }
    }

    /// The tier table with the floor and maintenance amount of each bracket (RSK-6, RSK-50).
    pub fn tiers(&self) -> Vec<Tier> {
        let mut out: Vec<Tier> = Vec::new();
        for (i, b) in self.brackets().into_iter().enumerate() {
            let (floor, amount) = match out.last() {
                None => (0, 0),
                Some(prev) => {
                    let cap = prev.bracket.notional_cap.unwrap_or_default();
                    let step = i128::from(b.mmr_bps.saturating_sub(prev.bracket.mmr_bps));
                    (
                        cap,
                        prev.maintenance_amount_bps
                            .saturating_add(cap.saturating_mul(step)),
                    )
                }
            };
            out.push(Tier {
                number: u32::try_from(i).unwrap_or(u32::MAX).saturating_add(1),
                bracket: b,
                notional_floor: floor,
                maintenance_amount_bps: amount,
            });
        }
        out
    }

    /// A maintenance amount of [`Tier`] (minor units × 10 000) as a decimal of whole units.
    pub fn maintenance_amount(&self, amount_bps: i128) -> Decimal {
        Decimal::try_from_i128_with_scale(amount_bps, self.settle_scale.saturating_add(4))
            .map_or(Decimal::MAX, |d| d.normalize())
    }

    /// The largest notional a position may reach at `leverage` (RSK-50): the cap of the last
    /// bracket whose max leverage is at least `leverage`; `None` when that bracket is unbounded,
    /// `Some(0)` when no bracket allows it.
    pub fn max_notional(&self, leverage: u32) -> Option<i128> {
        self.brackets()
            .into_iter()
            .take_while(|b| b.max_leverage >= leverage)
            .last()
            .map_or(Some(0), |b| b.notional_cap)
    }

    /// The symbol's max leverage: the first bracket's (RSK-6).
    pub fn max_leverage(&self) -> u32 {
        self.brackets
            .first()
            .map_or(MarketBracket::DEFAULT.max_leverage, |b| b.max_leverage)
    }

    /// The MMR of the first bracket, bps (RSK-3).
    pub fn mmr_bps(&self) -> u32 {
        self.brackets
            .first()
            .map_or(MarketBracket::DEFAULT.mmr_bps, |b| b.mmr_bps)
    }

    /// The member's leverage before one is set (FUT-15).
    pub fn default_leverage(&self) -> u32 {
        super::DEFAULT_LEVERAGE.min(self.max_leverage()).max(1)
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    /// A USDT perp with 6 decimals, tick 0.1, step 0.001, a 10 % band and 5 % slippage.
    fn market() -> Market {
        Market {
            symbol: "BTCUSDTPERP".into(),
            base_code: "BTC".into(),
            settle_asset_id: Uuid::nil(),
            settle_code: "USDT".into(),
            settle_scale: 6,
            tick_size: d("0.1"),
            step_size: d("0.001"),
            min_notional: d("5"),
            price_band_bps: 1_000,
            maker_fee_bps: 2,
            taker_fee_bps: 5,
            market_max_slippage_bps: 500,
            brackets: Vec::new(),
            status: MarketStatus::Trading,
            last_price: None,
        }
    }

    #[test]
    fn market_units_band_and_market_caps() {
        let m = market();
        // FUT-1: a lot at one tick is 0.0001 USDT = 100 minor units
        assert_eq!(m.spec().unwrap().quote_per_tick_lot, 100);
        let mut coarse = market();
        coarse.settle_scale = 3;
        assert_eq!(coarse.spec(), Err(UnitError::NotWhole));
        assert_eq!(m.ticks(d("100.3")), Some(1_003));
        assert_eq!(m.ticks(d("100.35")), None);
        assert_eq!(m.lots(d("0.002")), Some(2));
        assert_eq!(m.lots(d("0.0025")), None);
        assert_eq!(m.price(1_003), d("100.3"));
        assert_eq!(m.quantity(2), d("0.002"));
        assert_eq!(m.amount(-1_500_000), d("-1.5"));
        assert_eq!(m.minor(d("1.5")), Some(1_500_000));
        for bad in ["0", "-1", "0.0000001"] {
            assert_eq!(m.minor(d(bad)), None, "{bad}");
        }
        // FUT-11: within 10 % of the reference; anything without one
        assert!(m.in_band(d("90"), Some(d("100"))));
        assert!(m.in_band(d("110"), Some(d("100"))));
        assert!(!m.in_band(d("110.1"), Some(d("100"))));
        assert!(!m.in_band(d("89.9"), Some(d("100"))));
        assert!(m.in_band(d("1"), None));
        // FUT-12: a buy caps at 100 x 1.10 x 1.05 = 115.5, a sell at 100 x 0.90 x 0.95 = 85.5
        assert_eq!(m.market_cap(Side::Buy, d("100")), Some(1_155));
        assert_eq!(m.market_cap(Side::Sell, d("100")), Some(855));
        // rounded against the order: 101 gives 116.655 up and 86.355 down
        assert_eq!(m.market_cap(Side::Buy, d("101")), Some(1_167));
        assert_eq!(m.market_cap(Side::Sell, d("101")), Some(863));
        assert_eq!(
            m.market_cap(Side::Sell, d("0.1")),
            Some(1),
            "at least a tick"
        );
        for s in [
            MarketStatus::Trading,
            MarketStatus::ReduceOnly,
            MarketStatus::Halted,
        ] {
            assert_eq!(MarketStatus::parse(s.as_str()), s);
        }
        assert_eq!(MarketStatus::parse("?"), MarketStatus::Halted);
    }

    #[test]
    fn the_tier_table_sets_leverage_and_maintenance() {
        // RSK-6: no stored brackets reads as the default one
        let plain = market();
        assert_eq!(plain.brackets(), [MarketBracket::DEFAULT]);
        assert_eq!((plain.max_leverage(), plain.mmr_bps()), (20, 50));
        assert_eq!(plain.default_leverage(), 10);
        assert_eq!(plain.max_notional(20), None, "unbounded");
        assert_eq!(plain.max_notional(21), Some(0), "no bracket allows it");
        // RSK-50: floors and maintenance amounts keep the margin continuous at an edge
        let mut m = market();
        let bracket = |notional_cap, max_leverage, mmr_bps| MarketBracket {
            notional_cap,
            max_leverage,
            mmr_bps,
        };
        m.brackets = vec![
            bracket(Some(1_000_000), 5, 100),
            bracket(Some(5_000_000), 3, 250),
            bracket(None, 2, 500),
        ];
        let tiers = m.tiers();
        let floors: Vec<i128> = tiers.iter().map(|t| t.notional_floor).collect();
        assert_eq!(floors, [0, 1_000_000, 5_000_000]);
        let amounts: Vec<i128> = tiers.iter().map(|t| t.maintenance_amount_bps).collect();
        assert_eq!(amounts, [0, 150_000_000, 1_400_000_000]);
        assert_eq!(tiers[2].number, 3);
        assert_eq!(m.maintenance_amount(150_000_000), d("0.015"));
        assert_eq!(m.max_notional(5), Some(1_000_000));
        assert_eq!(m.max_notional(3), Some(5_000_000));
        assert_eq!(m.max_notional(2), None);
        assert_eq!(m.default_leverage(), 5);
    }
}
