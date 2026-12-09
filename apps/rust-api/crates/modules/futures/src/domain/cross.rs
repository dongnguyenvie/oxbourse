//! Cross margin in the module's terms (RSK-51): the margin type of a member on a symbol, and what
//! the wallet pays for a cross position when its own margin cannot, before the insurance fund
//! does: a fill's loss and fee (FUT-13) and a funding payment (RSK-34). Integer minor units only
//! (EXC-10).

use super::order::Side;
use super::position::{PositionState, Settlement};
use super::risk_loop::{FundingEffect, FundingPayment, funding_effect};

/// A member's margin type on a symbol (FUT-2, RSK-51); isolated until the member sets cross.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarginType {
    #[default]
    Isolated,
    Cross,
}

impl MarginType {
    /// The stored value: `isolated` or `cross`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Isolated => "isolated",
            Self::Cross => "cross",
        }
    }

    /// The contract value: `ISOLATED` or `CROSS`.
    pub const fn as_api(self) -> &'static str {
        match self {
            Self::Isolated => "ISOLATED",
            Self::Cross => "CROSS",
        }
    }

    /// Cross for `true`.
    pub const fn of(cross: bool) -> Self {
        if cross { Self::Cross } else { Self::Isolated }
    }
}

/// What the wallet pays for one fill side of a cross position (FUT-13, RSK-51): the parts of the
/// realized loss and of the fee the position margin could not pay, before the insurance fund.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WalletCover {
    /// Realized loss paid from `available` to the symbol's `PnL` account.
    pub loss: i128,
    /// Fee paid from `available` to `fees`.
    pub fee: i128,
}

/// Moves what the margin could not pay of a cross fill side from the fund's covers to the wallet
/// (RSK-51): `available` is the member's `available` before the fill; the wallet is what it holds
/// once the fill's release and profit are in and the loss paid from the release is out. The loss
/// is paid first, then the fee; whatever the wallet cannot pay stays on the fund.
pub fn wallet_cover(settlement: &mut Settlement, available: i128) -> WalletCover {
    let mut wallet = available
        .saturating_add(settlement.release)
        .saturating_add(settlement.profit)
        .saturating_sub(settlement.loss_from_release)
        .max(0);
    let loss = settlement.loss_cover.min(wallet).max(0);
    wallet -= loss;
    let fee = settlement.fee_cover.min(wallet).max(0);
    settlement.loss_cover -= loss;
    settlement.fee_cover -= fee;
    WalletCover { loss, fee }
}

/// The effect of a funding payment on a cross position (RSK-34, RSK-51): as
/// [`funding_effect`], but a payer whose margin cannot pay it all pays the rest from `available`
/// (a negative [`FundingEffect::available`]), at most what the wallet holds.
pub fn cross_funding_effect(
    position: &PositionState,
    payment: &FundingPayment,
    available: i128,
) -> FundingEffect {
    let mut effect = funding_effect(position, payment);
    let same = match position.side() {
        Some(Side::Buy) => payment.long,
        Some(Side::Sell) => !payment.long,
        None => false,
    };
    if same && payment.amount < 0 {
        let owed = payment.amount.saturating_neg();
        let rest = owed.saturating_sub(effect.margin.saturating_neg()).max(0);
        effect.available = -rest.min(available.max(0));
    }
    effect
}
