//! Cross margin in the risk service (RSK-51): on a mark tick of a symbol, each member holding an
//! open cross position there is weighed as an account (the wallet's `available` plus every cross
//! position at its symbol's newest mark the service has seen), and the account's verdict on the
//! symbol's position goes to the [`oxb_engine_risk::Liquidator`]: liquidate it when the account
//! is liquidatable and it is the account's worst position, its bankruptcy price backed by the rest
//! of the account. A tick of each symbol liquidates at most its own position of an account, so
//! the account is closed worst first until it is safe.

use std::collections::BTreeMap;

use oxb_engine_risk::{Amount, CrossAccount, CrossLeg, CrossVerdict, MemberId};
use oxb_kernel_core::AppError;
use oxb_mod_futures::app::CrossHolder;

use super::LiqSymbol;

/// The verdicts of the cross accounts in `holders` on their position on `symbol`, by member
/// (RSK-51). A position on a symbol the service does not watch is left out of its account.
pub(super) fn verdicts(
    state: &BTreeMap<String, LiqSymbol>,
    symbol: &str,
    holders: &[CrossHolder],
) -> Result<BTreeMap<MemberId, CrossVerdict>, AppError> {
    let mut out = BTreeMap::new();
    for holder in holders {
        let mut legs = Vec::with_capacity(holder.positions.len());
        let mut key = None;
        // the positions are in symbol order; the index is the leg's key
        for (i, (sym, position)) in holder.positions.iter().enumerate() {
            let Some(s) = state.get(sym) else { continue };
            let leg = CrossLeg::at(
                crate::adapters::futures_risk::isolated(position)?,
                &s.tiers,
                s.units,
                s.last_mark,
            )
            .map_err(AppError::internal)?;
            if sym == symbol {
                key = Some(i);
            }
            legs.push((i, leg));
        }
        let Some(key) = key else { continue };
        let account = CrossAccount::new(Amount::from_minor(holder.available), legs);
        if let Some(v) = account.verdict(key).map_err(AppError::internal)? {
            out.insert(MemberId(holder.member.as_u128()), v);
        }
    }
    Ok(out)
}
