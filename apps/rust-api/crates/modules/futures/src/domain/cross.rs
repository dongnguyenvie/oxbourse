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
/// [`funding_effect`], but a payer on the position it was computed on owes the whole `due` the
/// rate asked: its margin pays what it can, the rest comes from `available` (a negative
/// [`FundingEffect::available`]), at most what the wallet holds; the fund bears what is left.
pub fn cross_funding_effect(
    position: &PositionState,
    payment: &FundingPayment,
    available: i128,
) -> FundingEffect {
    let same = match position.side() {
        Some(Side::Buy) => payment.long,
        Some(Side::Sell) => !payment.long,
        None => false,
    };
    if !(same && payment.amount < 0) {
        return funding_effect(position, payment);
    }
    let owed = payment.due.max(payment.amount.saturating_neg());
    let from_margin = owed.min(position.margin.max(0));
    let rest = owed.saturating_sub(from_margin);
    FundingEffect {
        margin: from_margin.saturating_neg(),
        available: rest.min(available.max(0)).saturating_neg(),
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn long(margin: i128) -> PositionState {
        PositionState {
            size: 5,
            entry_value: 1_000,
            margin,
            leverage: 10,
            realized_pnl: 0,
        }
    }

    /// A long payer's payment as the funding engine records it: `due` asked, at most the margin
    /// at the funding time paid.
    fn payer(due: i128, margin: i128) -> FundingPayment {
        FundingPayment {
            member: Uuid::nil(),
            long: true,
            amount: -due.min(margin),
            due,
        }
    }

    #[test]
    fn a_cross_payer_pays_the_due_past_its_margin_from_available() {
        let e = |p: PositionState, f: FundingPayment, available| {
            let x = cross_funding_effect(&p, &f, available);
            (x.margin, x.available)
        };
        // RSK-34, RSK-51: the margin pays 3, available the other 7 of the due
        assert_eq!(e(long(3), payer(10, 3), 100), (-3, -7));
        // at most what available holds; the fund bears the rest
        assert_eq!(e(long(3), payer(10, 3), 4), (-3, -4));
        assert_eq!(e(long(0), payer(10, 0), 0), (0, 0));
        // a margin that covers it all: nothing from available
        assert_eq!(e(long(30), payer(10, 30), 100), (-10, 0));
        // not a payer on this position: as an isolated one
        assert_eq!(
            e(
                long(3),
                FundingPayment {
                    long: false,
                    ..payer(10, 3)
                },
                100
            ),
            (0, 0)
        );
        let receipt = FundingPayment {
            member: Uuid::nil(),
            long: true,
            amount: 7,
            due: 7,
        };
        assert_eq!(e(long(3), receipt, 100), (7, 0));
    }
}
