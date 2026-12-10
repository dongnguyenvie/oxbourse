//! What the risk service loop changes in the module's tables (RSK-22, RSK-25, RSK-34, FUT-10): a
//! liquidation fill's settlement as the engine computed it, a funding payment against the position
//! as it is when the payment is applied, and the resting reduce-only orders a position change
//! leaves too large. Integer minor units only (EXC-10).

use uuid::Uuid;

use super::order::Side;
use super::position::PositionState;

/// An account a liquidation fill moves money between (RSK-25), mapped to the ledger by the
/// projector: the member's `locked` (the position margin), `pnl:<SYMBOL>` (the counterparties),
/// `fees` and `insurance:<ASSET>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiqAccount {
    PositionMargin,
    Counterparty,
    Fees,
    Insurance,
    /// The member's `available`: pays what a cross position's margin cannot, before the fund, and
    /// takes back the margin a full close leaves (RSK-51).
    Wallet,
}

/// One movement of a liquidation fill: `amount` (> 0) from `from` to `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiqMove {
    pub from: LiqAccount,
    pub to: LiqAccount,
    pub amount: i128,
}

/// One liquidation fill as settled (RSK-21, RSK-22, RSK-25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidationSettled {
    /// Size after the fill (signed lots).
    pub size: i64,
    /// Entry value after the fill.
    pub entry_value: i128,
    /// Margin after the fill; zero when the fill closed the position.
    pub margin: i128,
    /// Realized `PnL` of the closed lots.
    pub realized_pnl: i128,
    /// The movements, in order; each balances on its own.
    pub moves: Vec<LiqMove>,
    /// The part of the covers the insurance fund did not hold (RSK-22, RSK-26).
    pub shortfall: i128,
}

/// A liquidation fill of one side (RSK-25): lots at a price, and the trading fee of the fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiquidationFill {
    pub ticks: u64,
    pub lots: u64,
    pub trading_fee: i128,
    /// The liquidation fee, bps of the notional at the fill price (`LIQ_FEE_BPS`, RSK-27).
    pub fee_bps: u32,
    /// The insurance fund before the fill, for the shortfall.
    pub insurance_balance: i128,
    /// A cross position (RSK-51): the member's `available` before the fill, which pays before
    /// the fund; `None` for an isolated one.
    pub wallet: Option<i128>,
}

/// One payment of a funding event (RSK-31): the member, the side of the position it was computed
/// on, the signed amount (negative paid out of the margin, at most it; positive received) and what
/// the rate asked (`due`, not signed): a cross payer pays `due` less what its margin pays from its
/// `available` (RSK-34, RSK-51).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FundingPayment {
    pub member: Uuid,
    pub long: bool,
    pub amount: i128,
    pub due: i128,
}

/// A funding event to apply (RSK-34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundingApplication {
    pub symbol: String,
    pub funding_time: i64,
    pub payments: Vec<FundingPayment>,
}

impl FundingApplication {
    /// The ledger key and reference of the payment of `member` (RSK-31, RSK-34).
    pub fn key(&self, member: Uuid) -> String {
        format!("funding:{}:{}:{member}", self.symbol, self.funding_time)
    }
}

/// What a funding payment does to the position as it is now (RSK-34): `margin` (signed) moves
/// between the position margin and the fund, `available` between the fund and the member's
/// `available` (≥ 0 from the fund; < 0 only for a cross payer, RSK-51, paid to the fund).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FundingEffect {
    pub margin: i128,
    pub available: i128,
}

/// The effect of `payment` on `position` (RSK-34). A payment is applied to the position it was
/// computed on: one still open on the same side. A payer pays at most its margin; a payer whose
/// position closed or flipped since pays nothing (its margin was released, the fund keeps the
/// difference); a receiver whose position closed or flipped is paid into `available`.
pub fn funding_effect(position: &PositionState, payment: &FundingPayment) -> FundingEffect {
    let same = match position.side() {
        Some(Side::Buy) => payment.long,
        Some(Side::Sell) => !payment.long,
        None => false,
    };
    match (payment.amount, same) {
        (a, true) if a < 0 => FundingEffect {
            margin: -(a.saturating_neg().min(position.margin.max(0))),
            available: 0,
        },
        (a, true) => FundingEffect {
            margin: a,
            available: 0,
        },
        (a, false) if a > 0 => FundingEffect {
            margin: 0,
            available: a,
        },
        _ => FundingEffect::default(),
    }
}

/// A resting reduce-only order of a member, for the FUT-10 check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestingReduceOnly {
    pub id: u64,
    pub side: Side,
    /// Lots not yet filled.
    pub remaining: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(size: i64, margin: i128) -> PositionState {
        PositionState {
            size,
            entry_value: if size == 0 { 0 } else { 1_000 },
            margin,
            leverage: 10,
            realized_pnl: 0,
        }
    }

    fn pay(long: bool, amount: i128) -> FundingPayment {
        FundingPayment {
            member: Uuid::nil(),
            long,
            amount,
            due: amount.abs(),
        }
    }

    #[test]
    fn funding_effect_on_the_position_as_it_is_now() {
        let e = |p: PositionState, f: FundingPayment| {
            let x = funding_effect(&p, &f);
            (x.margin, x.available)
        };
        // the position it was computed on: the margin moves, a payer at most its margin
        assert_eq!(e(pos(5, 10), pay(true, -5)), (-5, 0));
        assert_eq!(e(pos(5, 3), pay(true, -5)), (-3, 0));
        assert_eq!(e(pos(5, 0), pay(true, -5)), (0, 0));
        assert_eq!(e(pos(-5, 10), pay(false, -5)), (-5, 0));
        assert_eq!(e(pos(5, 10), pay(true, 7)), (7, 0));
        assert_eq!(e(pos(-5, 0), pay(false, 7)), (7, 0));
        // a payer that closed or flipped since pays nothing (the fund bears it)
        assert_eq!(e(pos(0, 0), pay(true, -5)), (0, 0));
        assert_eq!(e(pos(-5, 10), pay(true, -5)), (0, 0));
        // a receiver that closed or flipped is paid into available
        assert_eq!(e(pos(0, 0), pay(true, 7)), (0, 7));
        assert_eq!(e(pos(-5, 10), pay(true, 7)), (0, 7));
        assert_eq!(e(pos(5, 10), pay(false, 7)), (0, 7));
        // nothing to move
        assert_eq!(e(pos(5, 10), pay(true, 0)), (0, 0));
    }

    #[test]
    fn funding_keys_per_member_and_time() {
        let a = FundingApplication {
            symbol: "BTCUSDTPERP".into(),
            funding_time: 28_800_000,
            payments: vec![],
        };
        assert_eq!(
            a.key(Uuid::nil()),
            "funding:BTCUSDTPERP:28800000:00000000-0000-0000-0000-000000000000"
        );
    }
}
