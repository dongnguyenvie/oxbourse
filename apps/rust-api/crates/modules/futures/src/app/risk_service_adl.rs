//! ADL and the decision log in the risk service (RSK-52, RSK-54).
//!
//! **ADL**: a liquidation stage that would be a market close (RSK-24) is weighed against the
//! insurance fund: when the position's equity at mark (for a cross position, backed by the rest of
//! its account, RSK-51) is below zero by more than the fund holds, [`decide`] replaces the close
//! by an ADL of the opposite positions in profit, ranked by `PnL` % × effective leverage
//! ([`oxb_engine_risk::adl_ranking`]) and reduced in that order at the bankruptcy price until the
//! size is matched. One-way positions and both hedge sides (RSK-53) are in the same queue; a
//! member's own opposite side is not. An empty queue keeps the market close.
//!
//! **Decision log** (`evt.risk_<symbol>.0`, [`DecisionLog`]): every liquidation and ADL a mark
//! tick decides is appended before its commands, under the same message id, with the mark tick
//! and the [`MarkSet`] its cross verdicts used; an ADL also with the fund and the deficit it
//! weighed and the ranked reductions. The decision is a function of the positions, the wallets
//! and these recorded figures, so a replay from the record gives the same decision whatever order
//! the symbols' followers ran in (RSK-23, RSK-54).

use std::collections::BTreeMap;

use crate::domain::{AdlExecution, AdlLeg, PositionSide};
use oxb_engine_risk::{
    Amount, Direction, Isolated, Liquidation, LiquidationStage, MemberId, adl_deficit, adl_plan,
    adl_ranking, needs_adl,
};
use oxb_infra_eventlog::{EventLog, Subject};
use oxb_kernel_core::AppError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::risk_service::LiqSymbol;
use super::risk_service_cross::{CrossVerdicts, MarkSet};
use super::risk_service_hedge::HedgePositions;

/// The engine-name prefix of a symbol's decision log, `evt.risk_<symbol>.0`.
pub const ENGINE_PREFIX: &str = "risk_";

/// One reduction of an ADL as decided (RSK-52): the member, its side, the lots planned and its
/// queue score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedReduction {
    pub member: Uuid,
    pub position_side: String,
    pub lots: u64,
    /// `⌊uPnL × 10⁸ / entry value⌋ × ⌊notional × 10⁴ / equity⌋`, a decimal string.
    pub score: String,
}

/// One decision of a mark tick (RSK-54): a liquidation stage sent to the book, or an ADL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskDecision {
    /// The message id: the close's `liq:<symbol>:<mark seq>:<orderId>`, or the ADL's
    /// `adl:<symbol>:<mark seq>:<member>:<side>`.
    pub id: String,
    /// `liquidation` or `adl`.
    pub kind: String,
    pub symbol: String,
    /// The mark tick: its sequence in `evt.mark_<symbol>.0` and its mark, ticks.
    pub mark_seq: u64,
    pub mark: u64,
    /// The marks the tick's cross verdicts used, by symbol (RSK-51).
    pub marks: MarkSet,
    pub member: Uuid,
    pub position_side: String,
    /// `partial`, `full` or `fullMarket` (RSK-24).
    pub stage: String,
    /// The position is cross (RSK-51).
    pub cross: bool,
    /// The liquidation order (bit 63 set); for an ADL the id it took and never sent.
    pub order_id: u64,
    /// The margin ratio in bps (the account's for a cross position), `None` for equity ≤ 0.
    pub ratio_bps: Option<String>,
    pub bankruptcy_ticks: Option<u64>,
    /// An ADL: the fund weighed and the deficit at mark, settle minor units.
    pub fund: Option<String>,
    pub deficit: Option<String>,
    /// An ADL: the reductions, in queue order.
    pub reductions: Vec<RecordedReduction>,
}

fn stage_name(stage: LiquidationStage) -> &'static str {
    match stage {
        LiquidationStage::Partial => "partial",
        LiquidationStage::Full => "full",
        LiquidationStage::FullMarket => "fullMarket",
    }
}

impl RiskDecision {
    /// The record of liquidation `l` of `side` sent to the book.
    pub(super) fn liquidation(
        symbol: &str,
        marks: &MarkSet,
        side: PositionSide,
        l: &Liquidation,
        cross: bool,
    ) -> Self {
        Self {
            id: l.close_msg_id(symbol),
            kind: "liquidation".to_owned(),
            symbol: symbol.to_owned(),
            mark_seq: l.tick.seq,
            mark: l.tick.price.0,
            marks: marks.clone(),
            member: Uuid::from_u128(l.member.0),
            position_side: side.as_str().to_owned(),
            stage: stage_name(l.stage).to_owned(),
            cross,
            order_id: l.order_id.0,
            ratio_bps: l.ratio_bps.map(|r| r.to_string()),
            bankruptcy_ticks: l.bankruptcy_price.map(|t| t.0),
            fund: None,
            deficit: None,
            reductions: Vec::new(),
        }
    }
}

/// The decision log of the risk service (RSK-54).
pub(super) struct DecisionLog<'a> {
    pub(super) log: &'a dyn EventLog,
}

impl DecisionLog<'_> {
    /// The subject of `symbol`'s decisions.
    ///
    /// # Errors
    /// A symbol that is not a subject name.
    pub(super) fn subject(symbol: &str) -> Result<Subject, AppError> {
        let engine = format!("{ENGINE_PREFIX}{}", symbol.to_ascii_lowercase());
        Subject::evt(&engine, 0).map_err(AppError::internal)
    }

    /// Appends `decision` under its id; a repeat adds nothing (EXC-21).
    pub(super) async fn append(&self, decision: &RiskDecision) -> Result<(), AppError> {
        let subject = Self::subject(&decision.symbol)?;
        let bytes = serde_json::to_vec(decision).map_err(AppError::internal)?;
        self.log
            .append(&subject, &decision.id, &bytes, None)
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}

/// The position of `member` on `side` as the tick saw it, and whether it is cross; its margin is
/// backed by the rest of its account when cross (RSK-51).
fn backed_position(
    member: MemberId,
    side: PositionSide,
    positions: &BTreeMap<MemberId, Isolated>,
    hedged: &HedgePositions,
    cross: &CrossVerdicts,
) -> Option<(Isolated, bool)> {
    let (held, verdicts) = match side {
        PositionSide::Both => (positions, &cross.both),
        PositionSide::Long => (&hedged.long, &cross.long),
        PositionSide::Short => (&hedged.short, &cross.short),
    };
    let iso = *held.get(&member)?;
    match verdicts.get(&member) {
        Some(v) => Some((
            Isolated {
                margin: iso.margin.checked_add(v.backing).ok()?,
                ..iso
            },
            true,
        )),
        None => Some((iso, false)),
    }
}

/// What [`decide`] made of a market-close stage.
pub(super) struct Weighed {
    /// The deficit at mark the fund would cover by a market close (settle minor units).
    pub(super) deficit: i128,
    /// The ADL to apply instead of the close, and its record.
    pub(super) adl: Option<(AdlExecution, RiskDecision)>,
}

/// Weighs liquidation `l` of `side` (RSK-52): a market-close stage whose deficit at mark the
/// fund (`fund`, it may be below zero) does not hold is replaced by an ADL of the opposite
/// positions in profit, when there are any.
///
/// # Errors
/// An internal error on overflow.
#[allow(
    clippy::too_many_arguments,
    reason = "the state of one symbol at a mark, borrowed from separate fields of the loop"
)]
pub(super) fn decide(
    s: &LiqSymbol,
    marks: &MarkSet,
    side: PositionSide,
    l: &Liquidation,
    positions: &BTreeMap<MemberId, Isolated>,
    hedged: &HedgePositions,
    cross: &CrossVerdicts,
    fund: i128,
) -> Result<Weighed, AppError> {
    let symbol = s.symbol.as_str();
    let Some((backed, is_cross)) = backed_position(l.member, side, positions, hedged, cross) else {
        return Ok(Weighed {
            deficit: 0,
            adl: None,
        });
    };
    let mark = l.tick.price;
    let deficit = adl_deficit(&backed, s.units, mark).map_err(AppError::internal)?;
    let mut weighed = Weighed {
        deficit: deficit.minor(),
        adl: None,
    };
    let (Some(direction), Some(price)) = (backed.position.direction(), l.bankruptcy_price) else {
        return Ok(weighed);
    };
    if !needs_adl(l.stage, deficit, Amount::from_minor(fund)) {
        return Ok(weighed);
    }
    let long = direction == Direction::Long;
    // the opposite direction: one-way positions and the hedge side of that direction
    let opposite_hedge = if long { &hedged.short } else { &hedged.long };
    let opposite_side = if long {
        PositionSide::Short
    } else {
        PositionSide::Long
    };
    let candidates = positions
        .iter()
        .filter(|(_, p)| p.position.direction().is_some_and(|d| d != direction))
        .map(|(m, p)| ((*m, PositionSide::Both), *p))
        .chain(
            opposite_hedge
                .iter()
                .map(|(m, p)| ((*m, opposite_side), *p)),
        )
        .filter(|((m, _), _)| *m != l.member);
    let ranked = adl_ranking(candidates, s.units, mark).map_err(AppError::internal)?;
    let plan = adl_plan(backed.position.size(), &ranked);
    if plan.is_empty() {
        return Ok(weighed);
    }
    let member = Uuid::from_u128(l.member.0);
    let id = AdlExecution::id_of(symbol, l.tick.seq, member, side);
    let scores: BTreeMap<(MemberId, PositionSide), i128> =
        ranked.iter().map(|(k, _, score)| (*k, *score)).collect();
    let reductions: Vec<AdlLeg> = plan
        .iter()
        .map(|((m, ps), lots)| AdlLeg {
            member: Uuid::from_u128(m.0),
            side: *ps,
            lots: lots.0,
        })
        .collect();
    let record = RiskDecision {
        id: id.clone(),
        kind: "adl".to_owned(),
        fund: Some(fund.to_string()),
        deficit: Some(deficit.minor().to_string()),
        reductions: plan
            .iter()
            .map(|(k, lots)| RecordedReduction {
                member: Uuid::from_u128(k.0.0),
                position_side: k.1.as_str().to_owned(),
                lots: lots.0,
                score: scores.get(k).copied().unwrap_or(0).to_string(),
            })
            .collect(),
        ..RiskDecision::liquidation(symbol, marks, side, l, is_cross)
    };
    weighed.adl = Some((
        AdlExecution {
            id,
            symbol: symbol.to_owned(),
            long,
            bankrupt: AdlLeg {
                member,
                side,
                lots: backed.position.size().0,
            },
            ticks: price.0,
            reductions,
        },
        record,
    ));
    Ok(weighed)
}
