//! Entities and rules of the paper module (no IO): the faucet amount, the cooldown and the moves
//! that bring a member's paper USDT back to the faucet amount (PAP-1, PAP-5, PAP-6).

use chrono::{DateTime, Duration, Utc};
use oxb_kernel_core::{AppError, codes};
use oxb_mod_ledger_port::{MemberBalance, SubBalance, WalletType};

/// The asset of the paper book (PAP-5).
pub const ASSET_CODE: &str = "USDT";

/// What one claim credits, in major units (PAP-1).
pub const FAUCET_MAJOR: i128 = 10_000;

/// The wallet the faucet pays into and a reset returns to (PAP-5).
pub const FAUCET_WALLET: WalletType = WalletType::Funding;

/// The system account on the other side of every faucet and reset entry (PAP-5).
pub const FAUCET_ACCOUNT: &str = "paper_faucet";

/// The time between two claims (PAP-1).
#[must_use]
pub fn cooldown() -> Duration {
    Duration::hours(24)
}

/// The faucet amount in minor units of an asset of `scale` decimals.
///
/// # Errors
/// An internal error when the scale makes the amount overflow.
pub fn faucet_minor(scale: i16) -> Result<i128, AppError> {
    let exp = u32::try_from(scale).map_err(|_| AppError::internal("negative asset scale"))?;
    10_i128
        .checked_pow(exp)
        .and_then(|unit| unit.checked_mul(FAUCET_MAJOR))
        .ok_or_else(|| AppError::internal("faucet amount overflow"))
}

/// When the member may claim again; `None` when a claim is allowed now (PAP-1).
#[must_use]
pub fn next_claim_at(
    last_claimed_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    last_claimed_at
        .map(|t| t + cooldown())
        .filter(|next| *next > now)
}

/// One change of a paper balance: `delta` minor units added to (or taken from) a sub-balance of a
/// wallet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub wallet: WalletType,
    pub sub_balance: SubBalance,
    pub delta: i128,
}

/// The moves of a reset (PAP-6): the faucet wallet's available balance becomes `faucet` and every
/// other paper balance of the asset becomes zero. Funds still locked (an open order or stake)
/// refuse the reset, so no hold is left without its funds.
///
/// # Errors
/// `OPERATION_IN_PROGRESS` (409) while any locked balance is above zero.
pub fn reset_moves(balances: &[MemberBalance], faucet: i128) -> Result<Vec<Move>, AppError> {
    if balances
        .iter()
        .any(|b| b.sub_balance == SubBalance::Locked && b.balance.minor() != 0)
    {
        return Err(AppError::conflict(
            codes::OPERATION_IN_PROGRESS,
            "paper funds are locked by open orders",
        ));
    }
    let mut moves = Vec::new();
    let mut has_faucet_account = false;
    for b in balances {
        let is_faucet = b.wallet_type == FAUCET_WALLET && b.sub_balance == SubBalance::Available;
        has_faucet_account |= is_faucet;
        let target = if is_faucet { faucet } else { 0 };
        let delta = target - b.balance.minor();
        if delta != 0 {
            moves.push(Move {
                wallet: b.wallet_type,
                sub_balance: b.sub_balance,
                delta,
            });
        }
    }
    if !has_faucet_account {
        moves.push(Move {
            wallet: FAUCET_WALLET,
            sub_balance: SubBalance::Available,
            delta: faucet,
        });
    }
    Ok(moves)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: next_claim_at and reset_moves (cooldown edge, locked refusal, zeroing)"]
    fn paper_rules() {}
}
