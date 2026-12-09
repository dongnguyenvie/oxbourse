//! Auto-deleveraging (ADL, RSK-52): when the insurance fund cannot cover a bankrupt position, the
//! opposite positions in profit are reduced at the bankruptcy price instead of closing it into
//! the book past that price.
//!
//! - [`adl_deficit`]: what a position's equity at mark is below zero, the loss a market close at
//!   mark would ask the fund to cover.
//! - [`needs_adl`]: a liquidation stage that would be a market close (RSK-24) is deleveraged
//!   instead when its deficit is above zero and the fund holds less than it.
//! - [`adl_score`] / [`adl_ranking`]: the queue of the opposite side, `PnL` % × effective leverage,
//!   highest first; [`adl_quintile`] the bucket a member sees (5 = first in line).
//! - [`adl_plan`]: the lots taken from each ranked position, in order, until the bankrupt size is
//!   matched.
//!
//! Integers only (EXC-10): the score is `⌊uPnL × 10⁸ / entry value⌋ × ⌊notional × 10⁴ / equity⌋`
//! at the mark, so the same marks and positions give the same queue (RSK-23).

use oxb_engine_matching::{Lots, Ticks};
use oxb_kernel_money::Amount;

use crate::RiskError;
use crate::liquidation::LiquidationStage;
use crate::margin::Isolated;
use crate::position::ContractUnits;

/// Scale of the `PnL` share in an ADL score (10⁸ = 100 %).
pub const ADL_PNL_SCALE: i128 = 100_000_000;
/// Scale of the effective leverage in an ADL score (10⁴ = 1×).
pub const ADL_LEVERAGE_SCALE: i128 = 10_000;
/// Number of buckets of the ADL queue a member sees.
pub const ADL_QUINTILES: u8 = 5;

/// What `isolated`'s equity at `mark` (margin + unrealized `PnL`) is below zero; zero for an
/// equity ≥ 0. For a cross position pass the margin backed by the rest of the account (RSK-51).
///
/// # Errors
/// [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
pub fn adl_deficit(
    isolated: &Isolated,
    units: ContractUnits,
    mark: Ticks,
) -> Result<Amount, RiskError> {
    if isolated.position.is_flat() {
        return Ok(Amount::ZERO);
    }
    let upnl = isolated.position.unrealized_pnl(units, mark)?.minor();
    let equity = isolated
        .margin
        .minor()
        .checked_add(upnl)
        .ok_or(RiskError::Overflow)?;
    Ok(Amount::from_minor(
        equity.min(0).checked_neg().ok_or(RiskError::Overflow)?,
    ))
}

/// True when a liquidation `stage` is deleveraged instead of sent (RSK-52): it would be a market
/// close (the stages at the bankruptcy price cost the fund nothing), the position's `deficit` at
/// mark is above zero and the fund (`fund`, it may be below zero) holds less than it.
pub fn needs_adl(stage: LiquidationStage, deficit: Amount, fund: Amount) -> bool {
    stage == LiquidationStage::FullMarket && deficit.minor() > 0 && fund.minor() < deficit.minor()
}

/// The ADL score of `isolated` at `mark` (RSK-52): `None` for a flat position or one not in
/// profit, else `⌊uPnL × 10⁸ / entry value⌋ × ⌊notional × 10⁴ / (margin + uPnL)⌋`, the `PnL`
/// share times the effective leverage.
///
/// # Errors
/// [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
pub fn adl_score(
    isolated: &Isolated,
    units: ContractUnits,
    mark: Ticks,
) -> Result<Option<i128>, RiskError> {
    if isolated.position.is_flat() {
        return Ok(None);
    }
    let upnl = isolated.position.unrealized_pnl(units, mark)?.minor();
    if upnl <= 0 {
        return Ok(None);
    }
    let entry = isolated.position.entry_value().minor();
    let equity = isolated
        .margin
        .minor()
        .max(0)
        .checked_add(upnl)
        .ok_or(RiskError::Overflow)?;
    if entry <= 0 || equity <= 0 {
        return Ok(None);
    }
    let notional = isolated.position.notional(units, mark)?.minor();
    let share = upnl.checked_mul(ADL_PNL_SCALE).ok_or(RiskError::Overflow)? / entry;
    let leverage = notional
        .checked_mul(ADL_LEVERAGE_SCALE)
        .ok_or(RiskError::Overflow)?
        / equity;
    share
        .checked_mul(leverage)
        .map(Some)
        .ok_or(RiskError::Overflow)
}

/// The ADL queue of `positions` at `mark` (RSK-52): the ones in profit with their score, highest
/// score first, ties by key (`K`, the member and side), so the order never depends on the
/// caller's.
///
/// # Errors
/// As [`adl_score`].
pub fn adl_ranking<K: Ord + Copy>(
    positions: impl IntoIterator<Item = (K, Isolated)>,
    units: ContractUnits,
    mark: Ticks,
) -> Result<Vec<(K, Isolated, i128)>, RiskError> {
    let mut out = Vec::new();
    for (key, iso) in positions {
        if let Some(score) = adl_score(&iso, units, mark)? {
            out.push((key, iso, score));
        }
    }
    out.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    Ok(out)
}

/// The quintile a member sees of the place `index` (0 = first in line) in a queue of `count`
/// (RSK-52): 5 for the first fifth, down to 1 for the last; 0 outside the queue.
pub fn adl_quintile(index: usize, count: usize) -> u8 {
    if index >= count {
        return 0;
    }
    let buckets = usize::from(ADL_QUINTILES);
    let bucket = index.saturating_mul(buckets) / count;
    ADL_QUINTILES - u8::try_from(bucket).unwrap_or(ADL_QUINTILES - 1)
}

/// The reductions of an ADL of `lots` (RSK-52): each ranked position in order gives
/// min(its size, what is left), until the lots are matched; positions past that give nothing.
/// The sum is less than `lots` when the queue holds too little.
pub fn adl_plan<K: Copy>(lots: Lots, ranked: &[(K, Isolated, i128)]) -> Vec<(K, Lots)> {
    let mut left = lots.0;
    let mut out = Vec::new();
    for (key, iso, _) in ranked {
        if left == 0 {
            break;
        }
        let take = iso.position.size().0.min(left);
        if take > 0 {
            out.push((*key, Lots(take)));
            left -= take;
        }
    }
    out
}
