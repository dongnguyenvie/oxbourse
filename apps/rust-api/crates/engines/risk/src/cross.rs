//! Cross margin (RSK-51): a member's cross positions share the free collateral of the futures
//! wallet, the margin ratio is the account's, and liquidation closes the cross position with the
//! worst ratio first until the account is safe.
//!
//! A cross position keeps its own margin (the initial margin of its opening lots, as an isolated
//! one, so admission and leverage are unchanged, RSK-7, RSK-10), but what backs it is the whole
//! account: the wallet's `available` and the equity of the member's other cross positions.
//!
//! - [`CrossLeg`]: one cross position with its margin ratio at its symbol's mark (RSK-3).
//! - [`CrossAccount`]: the legs of one member plus the wallet; [`CrossAccount::ratio`] is the
//!   account ratio Σ maintenance / (wallet + Σ (margin + unrealized `PnL`)), and
//!   [`CrossAccount::verdict`] tells the [`crate::Liquidator`] whether a leg is the one to
//!   liquidate on a tick of its symbol ([`CrossVerdict`]).
//! - [`settle_cross_liquidation_fill`]: the postings of one liquidation fill of a cross position;
//!   the wallet pays what the position margin cannot before the insurance fund does, and the margin
//!   left after a full close goes back to the wallet (RSK-25, RSK-51).
//!
//! Every amount is an integer count of settle minor units (EXC-10); the legs are given in a fixed
//! order by the caller (symbol order), so the same marks and positions give the same verdicts
//! (RSK-23).

use std::cmp::Reverse;

use oxb_engine_matching::Ticks;
use oxb_kernel_money::Amount;

use crate::RiskError;
use crate::liquidation::{FillSettlement, LiqAccount, LiqFlow, LiqPosting, LiquidationFill};
use crate::margin::{Isolated, MarginRatio, MarginTiers, fee_on};
use crate::position::ContractUnits;

/// One cross position of an account and its margin ratio at its symbol's mark (RSK-3, RSK-51).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossLeg {
    /// The position and its own margin.
    pub position: Isolated,
    /// Maintenance margin and equity (margin + unrealized `PnL`) of the position alone.
    pub ratio: MarginRatio,
}

impl CrossLeg {
    /// The leg at `mark`; with no mark yet the position counts at its entry value (no
    /// unrealized `PnL`, maintenance margin of the entry value).
    ///
    /// # Errors
    /// [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
    pub fn at(
        position: Isolated,
        tiers: &MarginTiers,
        units: ContractUnits,
        mark: Option<Ticks>,
    ) -> Result<Self, RiskError> {
        let ratio = match mark {
            Some(mark) => position.margin_ratio(tiers, units, mark)?,
            None => MarginRatio {
                maintenance: tiers.maintenance_margin(position.position.entry_value())?,
                equity: position.margin,
            },
        };
        Ok(Self { position, ratio })
    }
}

/// What the account says of one of its legs on a mark tick of the leg's symbol (RSK-51).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossVerdict {
    /// The account is liquidatable (ratio ≥ 1 or equity ≤ 0) and this leg has the worst ratio.
    pub liquidatable: bool,
    /// The account's margin ratio in bps, `None` for an account equity ≤ 0 (the order of
    /// liquidations within a tick, RSK-23).
    pub ratio_bps: Option<i128>,
    /// What the rest of the account adds behind the leg: account equity − the leg's equity, never
    /// below zero. The bankruptcy price of the leg is that of its margin plus this (RSK-13).
    pub backing: Amount,
}

/// One member's cross account (RSK-51): the wallet's free collateral and the cross positions, in
/// the caller's order (`K`, the symbol).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossAccount<K> {
    wallet: Amount,
    legs: Vec<(K, CrossLeg)>,
}

impl<K: Ord + Copy> CrossAccount<K> {
    /// The account of `wallet` (the futures wallet's `available`, never below zero) and its
    /// open cross positions; flat legs are dropped.
    pub fn new(wallet: Amount, legs: impl IntoIterator<Item = (K, CrossLeg)>) -> Self {
        let mut legs: Vec<(K, CrossLeg)> = legs
            .into_iter()
            .filter(|(_, l)| !l.position.position.is_flat())
            .collect();
        legs.sort_by_key(|(k, _)| *k);
        Self {
            wallet: Amount::from_minor(wallet.minor().max(0)),
            legs,
        }
    }

    /// The legs, in key order.
    pub fn legs(&self) -> impl Iterator<Item = &(K, CrossLeg)> {
        self.legs.iter()
    }

    /// The account's margin ratio (RSK-51): Σ maintenance margin over wallet + Σ leg equity.
    ///
    /// # Errors
    /// [`RiskError::Overflow`].
    pub fn ratio(&self) -> Result<MarginRatio, RiskError> {
        let mut maintenance = 0_i128;
        let mut equity = self.wallet.minor();
        for (_, leg) in &self.legs {
            maintenance = maintenance
                .checked_add(leg.ratio.maintenance.minor())
                .ok_or(RiskError::Overflow)?;
            equity = equity
                .checked_add(leg.ratio.equity.minor())
                .ok_or(RiskError::Overflow)?;
        }
        Ok(MarginRatio {
            maintenance: Amount::from_minor(maintenance),
            equity: Amount::from_minor(equity),
        })
    }

    /// The leg with the worst ratio (equity ≤ 0 first, then the largest ratio), ties to the
    /// lowest key; `None` with no open leg.
    pub fn worst(&self) -> Option<K> {
        self.legs
            .iter()
            .min_by_key(|(k, leg)| (Reverse(leg.ratio.bps().unwrap_or(i128::MAX)), *k))
            .map(|(k, _)| *k)
    }

    /// The verdict on leg `key` (RSK-51): liquidatable when the account is and `key` is the
    /// worst leg; `None` for a key the account does not hold.
    ///
    /// # Errors
    /// [`RiskError::Overflow`].
    pub fn verdict(&self, key: K) -> Result<Option<CrossVerdict>, RiskError> {
        let Some((_, leg)) = self.legs.iter().find(|(k, _)| *k == key) else {
            return Ok(None);
        };
        let ratio = self.ratio()?;
        let backing = ratio
            .equity
            .minor()
            .checked_sub(leg.ratio.equity.minor())
            .ok_or(RiskError::Overflow)?
            .max(0);
        Ok(Some(CrossVerdict {
            liquidatable: ratio.is_liquidatable() && self.worst() == Some(key),
            ratio_bps: ratio.bps(),
            backing: Amount::from_minor(backing),
        }))
    }
}

/// Settles one fill of a liquidation order of a cross position (RSK-25, RSK-51), in this order:
/// the realized profit to the margin or the loss from it, the trading fee from it; what the
/// margin cannot pay of either is paid from the wallet (`wallet`, the member's `available` before
/// the fill), then by the fund. A fill that closes the position moves the liquidation fee
/// (`fee_bps` of the notional closed at the fill price, at most what the margin and the wallet
/// have left) to the fund, from the margin first, and the rest of the margin back to the wallet;
/// a fill that leaves size keeps what is left as the position margin. `insurance_balance` is the
/// fund before the fill, for the shortfall (RSK-22, RSK-26).
///
/// # Errors
/// [`RiskError::NoPosition`], [`RiskError::NotClosing`], [`RiskError::ZeroAmount`] for a negative
/// trading fee, [`RiskError::ZeroSize`], [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
pub fn settle_cross_liquidation_fill(
    isolated: &Isolated,
    units: ContractUnits,
    fill: LiquidationFill,
    fee_bps: u32,
    wallet: Amount,
    insurance_balance: Amount,
) -> Result<FillSettlement, RiskError> {
    let Some(direction) = isolated.position.direction() else {
        return Err(RiskError::NoPosition);
    };
    if fill.size.0 > isolated.position.size().0 {
        return Err(RiskError::NotClosing);
    }
    if fill.trading_fee.minor() < 0 {
        return Err(RiskError::ZeroAmount);
    }
    let mut position = isolated.position;
    let effect = position.apply_fill(units, direction.closing_side(), fill.price, fill.size)?;
    let r = effect.realized_pnl.minor();
    let mut flows = CrossFlows {
        postings: Vec::new(),
        margin: isolated.margin.minor().max(0),
        wallet: wallet.minor().max(0),
        covers: 0,
        fund_in: 0,
    };
    if r > 0 {
        flows.push(
            LiqAccount::Counterparty,
            LiqAccount::PositionMargin,
            r,
            LiqFlow::Profit,
        );
        flows.margin = flows.margin.checked_add(r).ok_or(RiskError::Overflow)?;
    } else {
        let loss = r.checked_neg().ok_or(RiskError::Overflow)?;
        flows.pay(
            loss,
            LiqAccount::Counterparty,
            LiqFlow::Loss,
            LiqFlow::LossCover,
        )?;
    }
    flows.pay(
        fill.trading_fee.minor(),
        LiqAccount::Fees,
        LiqFlow::TradingFee,
        LiqFlow::FeeCover,
    )?;
    if position.is_flat() {
        flows.close_out(fee_on(units.value(fill.price, fill.size)?, fee_bps)?.minor())?;
    }
    let CrossFlows {
        postings,
        margin,
        covers,
        fund_in,
        ..
    } = flows;
    let delta = fund_in.checked_sub(covers).ok_or(RiskError::Overflow)?;
    let fund_after = insurance_balance
        .minor()
        .checked_add(delta)
        .ok_or(RiskError::Overflow)?;
    let shortfall = if covers > 0 && fund_after < 0 {
        fund_after
            .checked_neg()
            .ok_or(RiskError::Overflow)?
            .min(covers)
    } else {
        0
    };
    Ok(FillSettlement {
        after: Isolated {
            position,
            margin: Amount::from_minor(margin),
            leverage: isolated.leverage,
        },
        realized_pnl: effect.realized_pnl,
        postings,
        insurance_delta: Amount::from_minor(delta),
        shortfall: Amount::from_minor(shortfall),
    })
}

/// The postings of one cross liquidation fill as they are built: what is left of the margin and
/// of the wallet, what the fund covered and what it took.
struct CrossFlows {
    postings: Vec<LiqPosting>,
    margin: i128,
    wallet: i128,
    covers: i128,
    fund_in: i128,
}

impl CrossFlows {
    fn push(&mut self, from: LiqAccount, to: LiqAccount, amount: i128, flow: LiqFlow) {
        if amount > 0 {
            self.postings.push(LiqPosting {
                from,
                to,
                amount: Amount::from_minor(amount),
                flow,
            });
        }
    }

    /// A full close (RSK-25, RSK-51): the liquidation fee `owed` to the fund from the margin, then
    /// the wallet, at most what they have left; the rest of the margin back to the wallet.
    fn close_out(&mut self, owed: i128) -> Result<(), RiskError> {
        let from_margin = owed.min(self.margin).max(0);
        self.push(
            LiqAccount::PositionMargin,
            LiqAccount::Insurance,
            from_margin,
            LiqFlow::LiquidationFee,
        );
        self.margin -= from_margin;
        let from_wallet = (owed - from_margin).min(self.wallet).max(0);
        self.push(
            LiqAccount::Wallet,
            LiqAccount::Insurance,
            from_wallet,
            LiqFlow::LiquidationFee,
        );
        self.wallet -= from_wallet;
        self.fund_in = from_margin
            .checked_add(from_wallet)
            .ok_or(RiskError::Overflow)?;
        self.push(
            LiqAccount::PositionMargin,
            LiqAccount::Wallet,
            self.margin,
            LiqFlow::Remainder,
        );
        self.margin = 0;
        Ok(())
    }

    /// Pays `owed` to `to` from the margin, then the wallet, the fund covering the rest.
    fn pay(
        &mut self,
        owed: i128,
        to: LiqAccount,
        flow: LiqFlow,
        cover: LiqFlow,
    ) -> Result<(), RiskError> {
        let owed = owed.max(0);
        let from_margin = owed.min(self.margin).max(0);
        let from_wallet = (owed - from_margin).min(self.wallet).max(0);
        let rest = owed - from_margin - from_wallet;
        self.push(LiqAccount::PositionMargin, to, from_margin, flow);
        self.push(LiqAccount::Wallet, to, from_wallet, flow);
        self.push(LiqAccount::Insurance, to, rest, cover);
        self.margin -= from_margin;
        self.wallet -= from_wallet;
        self.covers = self.covers.checked_add(rest).ok_or(RiskError::Overflow)?;
        Ok(())
    }
}
