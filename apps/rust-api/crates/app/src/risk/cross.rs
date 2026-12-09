//! Cross margin in the risk service (RSK-51): on a mark tick of a symbol, each member holding an
//! open cross position there is weighed as an account (the wallet's `available` plus every cross
//! position at its symbol's mark in the tick's [`MarkSet`]), and the account's verdict on the
//! symbol's position goes to the [`oxb_engine_risk::Liquidator`]: liquidate it when the account
//! is liquidatable and it is the account's worst position, its bankruptcy price backed by the rest
//! of the account. A tick of each symbol liquidates at most its own position of an account, so
//! the account is closed worst first until it is safe.
//!
//! The marks of the other symbols are the newest the service has run, which depends on the order
//! the symbols' followers ran; so the [`MarkSet`] a tick used (each symbol's mark and the sequence
//! of its tick in `evt.mark_<symbol>.0`) is recorded with every decision it made (RSK-54), and the
//! verdicts are a function of the positions, the wallets and that set alone: a replay passes the
//! recorded set to [`verdicts`] and gets the same verdicts.

use std::collections::BTreeMap;

use oxb_engine_risk::{Amount, CrossAccount, CrossLeg, CrossVerdict, MemberId, Ticks};
use oxb_kernel_core::AppError;
use oxb_mod_futures::app::CrossHolder;
use oxb_mod_futures::domain::PositionSide;

use super::LiqSymbol;

/// The mark of one symbol a decision used: the mark in ticks and the sequence of its tick in
/// `evt.mark_<symbol>.0` (its version, RSK-54).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecordedMark {
    pub(crate) mark: u64,
    pub(crate) seq: u64,
}

/// The marks a mark tick's decisions used, by symbol (RSK-54); a symbol with no mark run yet is
/// absent (its positions count at their entry value, RSK-51).
pub(crate) type MarkSet = BTreeMap<String, RecordedMark>;

/// The newest mark the service has run of every symbol it watches.
pub(super) fn mark_set(state: &BTreeMap<String, LiqSymbol>) -> MarkSet {
    state
        .iter()
        .filter_map(|(symbol, s)| s.last_mark.map(|m| (symbol.clone(), m)))
        .collect()
}

/// The verdicts on the positions of one symbol, by side (one-way, and the hedge sides of
/// RSK-53) and member.
#[derive(Debug, Default)]
pub(super) struct CrossVerdicts {
    pub(super) both: BTreeMap<MemberId, CrossVerdict>,
    pub(super) long: BTreeMap<MemberId, CrossVerdict>,
    pub(super) short: BTreeMap<MemberId, CrossVerdict>,
}

/// The verdicts of the cross accounts in `holders` on their positions on `symbol` (RSK-51): one
/// account per member over every symbol and side, each position at its symbol's mark in `marks`
/// (RSK-54), one verdict per side held on `symbol`. A position on a symbol the service does not
/// watch is left out of its account.
pub(super) fn verdicts(
    state: &BTreeMap<String, LiqSymbol>,
    symbol: &str,
    holders: &[CrossHolder],
    marks: &MarkSet,
) -> Result<CrossVerdicts, AppError> {
    let mut out = CrossVerdicts::default();
    for holder in holders {
        let mut legs = Vec::with_capacity(holder.positions.len());
        let mut here = Vec::new();
        // the positions are in (symbol, side) order; the index is the leg's key
        for (i, ((sym, side), position)) in holder.positions.iter().enumerate() {
            let Some(s) = state.get(sym) else { continue };
            let leg = CrossLeg::at(
                crate::adapters::futures_risk::isolated(position)?,
                &s.tiers,
                s.units,
                marks.get(sym).map(|m| Ticks(m.mark)),
            )
            .map_err(AppError::internal)?;
            if sym == symbol {
                here.push((i, *side));
            }
            legs.push((i, leg));
        }
        if here.is_empty() {
            continue;
        }
        let account = CrossAccount::new(Amount::from_minor(holder.available), legs);
        let member = MemberId(holder.member.as_u128());
        for (key, side) in here {
            if let Some(v) = account.verdict(key).map_err(AppError::internal)? {
                let map = match side {
                    PositionSide::Both => &mut out.both,
                    PositionSide::Long => &mut out.long,
                    PositionSide::Short => &mut out.short,
                };
                map.insert(member, v);
            }
        }
    }
    Ok(out)
}
