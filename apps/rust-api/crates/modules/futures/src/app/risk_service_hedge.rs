//! Hedge mode in the risk service (RSK-53): a member in hedge mode may hold a `long` and a `short`
//! position on one symbol, each an isolated position of its own. The [`Liquidator`] keeps one
//! episode per member, so each hedge side has a liquidator of its own next to the one-way
//! liquidator of the symbol, with order ids in a range of their own (below
//! `LIQUIDATION_ORDER_BIT`): one-way ids from the start sequence (ms × 2¹⁶, below 2⁵⁷), the long
//! side's with bit 61 set and the short side's with bit 62 set, so the three never meet. A
//! liquidation order on `sell` closes a long and on `buy` a short, which is how the futures
//! projector finds the side its fills settle (RSK-25). Conditional orders carry a position side
//! (FUT-7): there is one trigger book per side ([`SideBooks`]), and a side's liquidation expires
//! that side's untriggered orders.

use std::collections::BTreeMap;

use super::UseCases;
use crate::domain::PositionSide;
use oxb_engine_matching::{MemberId, OrderId};
use oxb_engine_risk::{
    ContractUnits, Isolated, Liquidation, LiquidationConfig, Liquidator, MarginTiers, PriceTick,
    TriggerBook,
};
use oxb_kernel_core::AppError;

use super::risk_service_cross::CrossVerdicts;

/// The bit of the long side's liquidation order sequences.
const LONG_SEQ_BIT: u64 = 1 << 61;
/// The bit of the short side's liquidation order sequences.
const SHORT_SEQ_BIT: u64 = 1 << 62;

/// The liquidators of the hedge positions of one symbol, one per side.
pub(super) struct HedgeLiquidators {
    long: Liquidator,
    short: Liquidator,
}

impl HedgeLiquidators {
    /// Liquidators with no episode, their sequences from `first_seq` (below 2⁶¹) in the range of
    /// their side.
    pub(super) fn new(config: LiquidationConfig, first_seq: u64) -> Self {
        let base = first_seq & (LONG_SEQ_BIT - 1);
        Self {
            long: Liquidator::restore(config, base | LONG_SEQ_BIT, []),
            short: Liquidator::restore(config, base | SHORT_SEQ_BIT, []),
        }
    }

    /// Evaluates the hedge positions at a mark tick (RSK-20, RSK-24), the long side first; a
    /// cross side follows its account's verdict (RSK-51); a liquidation cancels the member's
    /// triggers of its side in `triggers`. Each liquidation with its side.
    ///
    /// # Errors
    /// As [`Liquidator::on_mark`].
    pub(super) fn on_mark(
        &mut self,
        tick: PriceTick,
        tiers: &MarginTiers,
        units: ContractUnits,
        positions: &HedgePositions,
        cross: &CrossVerdicts,
        triggers: &mut SideBooks,
    ) -> Result<Vec<(PositionSide, Liquidation)>, AppError> {
        let long = self
            .long
            .on_mark_with(
                tick,
                tiers,
                units,
                &positions.long,
                &cross.long,
                &mut triggers.long,
            )
            .map_err(AppError::internal)?;
        let short = self
            .short
            .on_mark_with(
                tick,
                tiers,
                units,
                &positions.short,
                &cross.short,
                &mut triggers.short,
            )
            .map_err(AppError::internal)?;
        Ok(long
            .into_iter()
            .map(|l| (PositionSide::Long, l))
            .chain(short.into_iter().map(|l| (PositionSide::Short, l)))
            .collect())
    }

    /// The liquidator of `side`; `None` for the one-way side, which is not a hedge side.
    pub(super) fn side(&self, side: PositionSide) -> Option<&Liquidator> {
        match side {
            PositionSide::Long => Some(&self.long),
            PositionSide::Short => Some(&self.short),
            PositionSide::Both => None,
        }
    }

    /// [`HedgeLiquidators::side`], mutable.
    pub(super) fn side_mut(&mut self, side: PositionSide) -> Option<&mut Liquidator> {
        match side {
            PositionSide::Long => Some(&mut self.long),
            PositionSide::Short => Some(&mut self.short),
            PositionSide::Both => None,
        }
    }

    /// A liquidation order ended (RSK-24); false when neither side holds it.
    pub(super) fn on_order_ended(&mut self, id: OrderId) -> bool {
        self.long.on_order_ended(id) || self.short.on_order_ended(id)
    }
}

/// The trigger books of a symbol, one per position side (FUT-7, RSK-53): a member's conditional
/// orders of a side fire against its position of that side, so each book is evaluated against
/// the positions of its side alone.
#[derive(Default)]
pub(super) struct SideBooks {
    pub(super) both: TriggerBook,
    pub(super) long: TriggerBook,
    pub(super) short: TriggerBook,
}

impl SideBooks {
    /// The book of `side`.
    pub(super) fn of(&mut self, side: PositionSide) -> &mut TriggerBook {
        match side {
            PositionSide::Both => &mut self.both,
            PositionSide::Long => &mut self.long,
            PositionSide::Short => &mut self.short,
        }
    }
}

/// The open hedge positions of a symbol, by side and member.
#[derive(Default)]
pub(super) struct HedgePositions {
    pub(super) long: BTreeMap<MemberId, Isolated>,
    pub(super) short: BTreeMap<MemberId, Isolated>,
}

impl HedgePositions {
    /// Both sides, long first, in member order (for funding, RSK-31).
    pub(super) fn all(&self) -> impl Iterator<Item = (MemberId, Isolated)> + '_ {
        self.long
            .iter()
            .chain(self.short.iter())
            .map(|(m, p)| (*m, *p))
    }
}

/// The open hedge positions of `symbol` as stored (RSK-23, RSK-53).
pub(super) async fn hedge_positions(
    cases: &UseCases,
    symbol: &str,
) -> Result<HedgePositions, AppError> {
    let mut out = HedgePositions::default();
    for (member, side, p) in cases.open_hedge_positions(symbol).await? {
        let iso = super::risk_engine::isolated(&p)?;
        let member = MemberId(member.as_u128());
        match side {
            PositionSide::Long => {
                out.long.insert(member, iso);
            }
            PositionSide::Short => {
                out.short.insert(member, iso);
            }
            PositionSide::Both => {}
        }
    }
    Ok(out)
}
