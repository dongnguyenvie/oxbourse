//! Liquidation and the insurance fund (RSK-20..27): which positions a mark tick liquidates and in
//! what order, the matching commands that close them, and the balanced flows a liquidation fill
//! posts between the position margin, the counterparties, the fees account and the insurance fund.
//!
//! A position whose margin ratio is ≥ 1 at mark (RSK-3) is liquidated in stages (RSK-24): first a
//! **partial** close of [`LiquidationConfig::partial_bps`] of its size by an IOC order at the
//! bankruptcy price, then, if a later mark tick still finds it liquidatable, a **full** close at
//! the bankruptcy price, then full closes as market orders while lots are left. Each stage cancels
//! the member's resting and conditional orders on the symbol first. The [`Liquidator`] holds no
//! clock and iterates `BTreeMap`s only, so the same mark ticks over the same positions give the
//! same commands in the same order (RSK-23, EXC-22).
//!
//! [`settle_liquidation_fill`] turns one fill of a liquidation order into postings that each move
//! one amount from one account to another, so the entry balances by construction (LED-3) and the
//! insurance fund's change is exactly the liquidation fee and the remainder it takes less the
//! losses it covers (RSK-21, RSK-25). A cover larger than the fund holds is a
//! [`FillSettlement::shortfall`]: the fund (a system account, LED-6) goes below zero and staff are
//! alerted (RSK-22); the [`ShortfallPolicy`] of v2 is ADL (RSK-52): a market close the fund
//! cannot cover is replaced by reducing the opposite positions in profit ([`crate::needs_adl`]).

use std::cmp::Reverse;
use std::collections::BTreeMap;

use oxb_engine_matching::{
    Command, Lots, MarketAmount, MemberId, NewOrder, OrderId, OrderKind, Seq, Ticks, TimeInForce,
};
use oxb_kernel_money::Amount;

use crate::RiskError;
use crate::cross::CrossVerdict;
use crate::margin::{Isolated, MarginTiers, fee_on};
use crate::orders::{Conditional, PriceTick, TriggerBook, WorkingType};
use crate::position::ContractUnits;

/// Default liquidation fee, 0.5 % = 50 bps of the notional a full liquidation closes (RSK-21).
pub const DEFAULT_LIQUIDATION_FEE_BPS: u32 = 50;
/// Default share of the position a partial liquidation closes, 50 % = 5 000 bps (RSK-24).
pub const DEFAULT_PARTIAL_LIQUIDATION_BPS: u32 = 5_000;
/// The bit set in the id of every liquidation order (RSK-24): gateway order ids stay below it, so
/// a fill's order id alone tells a liquidation fill (the `liquidation` flag of RSK-20).
pub const LIQUIDATION_ORDER_BIT: u64 = 1 << 63;

/// True for the id of an order the [`Liquidator`] submitted (RSK-20, RSK-24).
pub const fn is_liquidation_order(id: OrderId) -> bool {
    id.0 & LIQUIDATION_ORDER_BIT != 0
}

/// What happens when the insurance fund cannot cover a loss (RSK-22, RSK-52).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShortfallPolicy {
    /// v2: a liquidation's market close whose deficit at mark the fund does not hold is replaced
    /// by auto-deleveraging the opposite positions in profit at the bankruptcy price
    /// ([`crate::needs_adl`], RSK-52); a cover that still finds the fund short (a fill past the
    /// mark, a member fill, funding) posts below zero and alerts staff. It replaces v1's
    /// reduce-only pause of the symbol.
    #[default]
    Adl,
}

/// Liquidation parameters of one symbol (RSK-21, RSK-24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiquidationConfig {
    /// Liquidation fee of a full close, bps of the notional closed at the fill price.
    pub fee_bps: u32,
    /// Share of the size a partial liquidation closes, bps; 0 or ≥ 10 000 skips the partial stage.
    pub partial_bps: u32,
    /// What a shortfall of the fund does.
    pub shortfall: ShortfallPolicy,
}

impl Default for LiquidationConfig {
    fn default() -> Self {
        Self {
            fee_bps: DEFAULT_LIQUIDATION_FEE_BPS,
            partial_bps: DEFAULT_PARTIAL_LIQUIDATION_BPS,
            shortfall: ShortfallPolicy::Adl,
        }
    }
}

/// The stage of a liquidation (RSK-24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LiquidationStage {
    /// IOC at the bankruptcy price for part of the size; no liquidation fee.
    Partial,
    /// IOC at the bankruptcy price for the whole size.
    Full,
    /// Market order (within the slippage cap, SPT-2) for what a full stage left; the fund covers a
    /// fill past the bankruptcy price (RSK-21).
    FullMarket,
}

/// A member's liquidation in progress on one symbol (RSK-24): the last stage submitted and the
/// order still working, if any. Part of the risk engine's snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Episode {
    /// The last stage submitted.
    pub stage: LiquidationStage,
    /// The liquidation order matching has not ended yet.
    pub in_flight: Option<OrderId>,
}

/// One liquidation a mark tick started (RSK-20, RSK-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Liquidation {
    /// The mark tick that found the position liquidatable.
    pub tick: PriceTick,
    /// The member.
    pub member: MemberId,
    /// The stage.
    pub stage: LiquidationStage,
    /// Margin ratio at the tick in bps, `None` for equity ≤ 0 (an infinite ratio).
    pub ratio_bps: Option<i128>,
    /// The bankruptcy price of the position at the tick (RSK-13).
    pub bankruptcy_price: Option<Ticks>,
    /// The member's conditional orders on the symbol, cancelled (release their margin).
    pub cancelled_triggers: Vec<Conditional>,
    /// `CancelAll` of the member's resting orders, appended before [`Liquidation::close`].
    pub cancel: Command,
    /// The id of the liquidation order.
    pub order_id: OrderId,
    /// The `Place` command of the liquidation order (reduce side, IOC or market).
    pub close: Command,
}

impl Liquidation {
    /// Message id of [`Liquidation::cancel`] (EXC-21): `liq:<symbol>:<mark seq>:<orderId>:cancel`.
    pub fn cancel_msg_id(&self, symbol: &str) -> String {
        format!("liq:{symbol}:{}:{}:cancel", self.tick.seq, self.order_id.0)
    }

    /// Message id of [`Liquidation::close`] (EXC-21): `liq:<symbol>:<mark seq>:<orderId>`, so a
    /// risk replay re-submitting the same liquidation adds nothing.
    pub fn close_msg_id(&self, symbol: &str) -> String {
        format!("liq:{symbol}:{}:{}", self.tick.seq, self.order_id.0)
    }
}

/// The liquidation state of one perp symbol (RSK-20, RSK-23, RSK-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Liquidator {
    config: LiquidationConfig,
    next_seq: u64,
    episodes: BTreeMap<MemberId, Episode>,
}

impl Liquidator {
    /// A liquidator with no liquidation in progress; order ids start at
    /// `LIQUIDATION_ORDER_BIT | 0`.
    pub fn new(config: LiquidationConfig) -> Self {
        Self {
            config,
            next_seq: 0,
            episodes: BTreeMap::new(),
        }
    }

    /// Restores a snapshot: the next order sequence and the episodes in progress.
    pub fn restore(
        config: LiquidationConfig,
        next_seq: u64,
        episodes: impl IntoIterator<Item = (MemberId, Episode)>,
    ) -> Self {
        Self {
            config,
            next_seq,
            episodes: episodes.into_iter().collect(),
        }
    }

    /// The parameters.
    pub fn config(&self) -> LiquidationConfig {
        self.config
    }

    /// The sequence the next liquidation order id carries.
    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    /// The liquidations in progress, by member.
    pub fn episodes(&self) -> impl Iterator<Item = (MemberId, Episode)> + '_ {
        self.episodes.iter().map(|(m, e)| (*m, *e))
    }

    /// Matching ended liquidation order `id` (filled, or the IOC remainder cancelled): the next
    /// mark tick may liquidate the member again. Returns false for an id it does not hold.
    pub fn on_order_ended(&mut self, id: OrderId) -> bool {
        for episode in self.episodes.values_mut() {
            if episode.in_flight == Some(id) {
                episode.in_flight = None;
                return true;
            }
        }
        false
    }

    /// Undoes the start of liquidation order `id` of `member` whose commands were never appended
    /// (RSK-28): the member's episode goes back to `previous`, the one it had before the tick
    /// (`None`: no episode), so the next mark tick decides it again. The order sequence is not
    /// taken back (ids stay unique). Returns false, changing nothing, when the member's episode
    /// does not hold `id` in flight.
    pub fn revert(&mut self, member: MemberId, id: OrderId, previous: Option<Episode>) -> bool {
        if self.episodes.get(&member).and_then(|e| e.in_flight) != Some(id) {
            return false;
        }
        match previous {
            Some(e) => self.episodes.insert(member, e),
            None => self.episodes.remove(&member),
        };
        true
    }

    /// Evaluates every position at a mark tick (RSK-20, RSK-23, RSK-24). A member with an order
    /// in flight waits; a member whose position is flat or no longer liquidatable ends its
    /// episode; every other liquidatable position is liquidated, largest margin ratio first (an
    /// equity ≤ 0 first of all), ties by member id. Each liquidation cancels the member's
    /// conditional orders in `triggers` and carries the matching commands to append, in order.
    ///
    /// # Errors
    /// [`RiskError::NotMarkTick`] for a last-price tick, [`RiskError::ZeroPrice`],
    /// [`RiskError::Overflow`]; nothing changes after an error.
    pub fn on_mark(
        &mut self,
        tick: PriceTick,
        tiers: &MarginTiers,
        units: ContractUnits,
        positions: &BTreeMap<MemberId, Isolated>,
        triggers: &mut TriggerBook,
    ) -> Result<Vec<Liquidation>, RiskError> {
        self.on_mark_with(tick, tiers, units, positions, &BTreeMap::new(), triggers)
    }

    /// [`Liquidator::on_mark`] with the members whose position on the symbol is cross (RSK-51):
    /// such a position is liquidated when its account's [`CrossVerdict`] says so (the account
    /// liquidatable and this its worst leg), ranked by the account's ratio, and its bankruptcy
    /// price counts the rest of the account behind it ([`CrossVerdict::backing`]). A member not in
    /// `cross` is isolated.
    ///
    /// # Errors
    /// As [`Liquidator::on_mark`]; nothing changes after an error.
    pub fn on_mark_with(
        &mut self,
        tick: PriceTick,
        tiers: &MarginTiers,
        units: ContractUnits,
        positions: &BTreeMap<MemberId, Isolated>,
        cross: &BTreeMap<MemberId, CrossVerdict>,
        triggers: &mut TriggerBook,
    ) -> Result<Vec<Liquidation>, RiskError> {
        if tick.source != WorkingType::Mark {
            return Err(RiskError::NotMarkTick);
        }
        let mut ended = Vec::new();
        for (member, episode) in &self.episodes {
            let open = positions.get(member).is_some_and(|p| !p.position.is_flat());
            if episode.in_flight.is_none() && !open {
                ended.push(*member);
            }
        }
        let mut due = Vec::new();
        for (member, isolated) in positions {
            if isolated.position.is_flat() {
                continue;
            }
            let episode = self.episodes.get(member);
            if episode.is_some_and(|e| e.in_flight.is_some()) {
                continue;
            }
            let (liquidatable, ratio_bps, backed) =
                standing(isolated, cross.get(member), tiers, units, tick.price)?;
            if liquidatable {
                let stage = self.next_stage(episode.map(|e| e.stage), isolated.position.size())?;
                let lots = self.stage_lots(stage, isolated.position.size())?;
                due.push((
                    *member,
                    ratio_bps,
                    stage,
                    lots,
                    backed.bankruptcy_price(units)?,
                    isolated.position.direction(),
                ));
            } else if episode.is_some() {
                ended.push(*member);
            }
        }
        // Largest ratio first; `None` (equity ≤ 0) is above every ratio.
        due.sort_by_key(|(member, bps, ..)| (Reverse(bps.unwrap_or(i128::MAX)), *member));

        for member in ended {
            self.episodes.remove(&member);
        }
        let mut out = Vec::with_capacity(due.len());
        for (member, ratio_bps, stage, lots, bankruptcy, direction) in due {
            let Some(direction) = direction else { continue };
            let order_id = OrderId(LIQUIDATION_ORDER_BIT | self.next_seq);
            self.next_seq = self
                .next_seq
                .checked_add(1)
                .filter(|s| *s < LIQUIDATION_ORDER_BIT)
                .ok_or(RiskError::Overflow)?;
            let kind = match (stage, bankruptcy) {
                (LiquidationStage::Partial | LiquidationStage::Full, Some(price)) => {
                    OrderKind::Limit {
                        price,
                        size: lots,
                        tif: TimeInForce::Ioc,
                    }
                }
                _ => OrderKind::Market {
                    amount: MarketAmount::Base(lots),
                },
            };
            self.episodes.insert(
                member,
                Episode {
                    stage,
                    in_flight: Some(order_id),
                },
            );
            out.push(Liquidation {
                tick,
                member,
                stage,
                ratio_bps,
                bankruptcy_price: bankruptcy,
                cancelled_triggers: triggers.cancel_all(member),
                cancel: Command::CancelAll { member },
                order_id,
                close: Command::Place(NewOrder {
                    id: order_id,
                    member,
                    side: direction.closing_side(),
                    kind,
                    seq: Seq(0),
                }),
            });
        }
        Ok(out)
    }

    /// The stage after `previous` (RSK-24): a new episode starts partial unless the partial size
    /// is the whole position; a partial is followed by a full close at the bankruptcy price, and
    /// a full close by market closes.
    fn next_stage(
        &self,
        previous: Option<LiquidationStage>,
        size: Lots,
    ) -> Result<LiquidationStage, RiskError> {
        Ok(match previous {
            None if self.partial_lots(size)?.0 < size.0 => LiquidationStage::Partial,
            None | Some(LiquidationStage::Partial) => LiquidationStage::Full,
            Some(LiquidationStage::Full | LiquidationStage::FullMarket) => {
                LiquidationStage::FullMarket
            }
        })
    }

    fn stage_lots(&self, stage: LiquidationStage, size: Lots) -> Result<Lots, RiskError> {
        match stage {
            LiquidationStage::Partial => self.partial_lots(size),
            LiquidationStage::Full | LiquidationStage::FullMarket => Ok(size),
        }
    }

    /// `⌈size × partial_bps / 10 000⌉` lots, the whole size when the partial stage is off.
    fn partial_lots(&self, size: Lots) -> Result<Lots, RiskError> {
        if self.config.partial_bps == 0 || self.config.partial_bps >= 10_000 {
            return Ok(size);
        }
        let scaled = u128::from(size.0)
            .checked_mul(u128::from(self.config.partial_bps))
            .ok_or(RiskError::Overflow)?;
        let lots = scaled.div_ceil(10_000);
        u64::try_from(lots)
            .map(Lots)
            .map_err(|_| RiskError::Overflow)
    }
}

/// Whether `isolated` is due at `price`, its ratio in bps for the order of the tick, and the
/// position its bankruptcy price is taken from: its own, or for a cross position (RSK-51) the
/// account's verdict and its margin plus the rest of the account behind it.
fn standing(
    isolated: &Isolated,
    cross: Option<&CrossVerdict>,
    tiers: &MarginTiers,
    units: ContractUnits,
    price: Ticks,
) -> Result<(bool, Option<i128>, Isolated), RiskError> {
    if let Some(v) = cross {
        let backed = Isolated {
            margin: isolated
                .margin
                .checked_add(v.backing)
                .map_err(|_| RiskError::Overflow)?,
            ..*isolated
        };
        return Ok((v.liquidatable, v.ratio_bps, backed));
    }
    let ratio = isolated.margin_ratio(tiers, units, price)?;
    Ok((ratio.is_liquidatable(), ratio.bps(), *isolated))
}

/// An account a liquidation fill moves money between (RSK-25). The risk service maps them to
/// ledger accounts: the member's `futures` position margin, the symbol's `PnL` settlement with the
/// counterparties (as for any perp trade), `fees` and `insurance:<asset>` (LED-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LiqAccount {
    /// The liquidated position's isolated margin.
    PositionMargin,
    /// The counterparties' side of the realized `PnL`.
    Counterparty,
    /// The exchange fees account.
    Fees,
    /// The insurance fund of the settle asset.
    Insurance,
    /// The member's `available` in the futures wallet: pays what a cross position's margin
    /// cannot, before the fund, and takes back the margin a full close leaves (RSK-51).
    Wallet,
}

/// Why an amount moves (RSK-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LiqFlow {
    /// A realized loss paid from the margin.
    Loss,
    /// A realized profit added to the margin.
    Profit,
    /// The fill's trading fee paid from the margin.
    TradingFee,
    /// The part of the loss the margin could not pay, paid by the fund.
    LossCover,
    /// The part of the trading fee the margin could not pay, paid by the fund.
    FeeCover,
    /// The liquidation fee to the fund (full stages only).
    LiquidationFee,
    /// The margin left after a full close, to the fund.
    Remainder,
}

/// One balanced movement: `amount` (> 0) from `from` to `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiqPosting {
    /// The account debited of its holding.
    pub from: LiqAccount,
    /// The account credited.
    pub to: LiqAccount,
    /// Settle minor units, > 0.
    pub amount: Amount,
    /// Why.
    pub flow: LiqFlow,
}

/// One fill of a liquidation order (RSK-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiquidationFill {
    /// The fill price.
    pub price: Ticks,
    /// Lots filled; at most the position size.
    pub size: Lots,
    /// The trading fee matching charged the liquidated member on the fill (≥ 0).
    pub trading_fee: Amount,
}

/// What one liquidation fill posts and leaves (RSK-21, RSK-22, RSK-25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FillSettlement {
    /// The position after the fill; margin zero when it closed out.
    pub after: Isolated,
    /// Realized `PnL` of the closed lots (RSK-2).
    pub realized_pnl: Amount,
    /// The postings, in order; each balances on its own.
    pub postings: Vec<LiqPosting>,
    /// Net change of the insurance fund: liquidation fee + remainder − covers.
    pub insurance_delta: Amount,
    /// The part of the covers the fund did not hold (it ends below zero), zero when covered.
    pub shortfall: Amount,
}

impl FillSettlement {
    /// True when the fund could not cover the fill (RSK-22): under [`ShortfallPolicy::PauseReduceOnly`]
    /// the symbol turns reduce-only for all and staff are alerted.
    pub fn is_shortfall(&self) -> bool {
        self.shortfall.minor() > 0
    }

    /// The sum of the postings into `account` less those out of it.
    pub fn net(&self, account: LiqAccount) -> Amount {
        Amount::from_minor(
            self.postings
                .iter()
                .map(|p| {
                    if p.to == account {
                        p.amount.minor()
                    } else if p.from == account {
                        -p.amount.minor()
                    } else {
                        0
                    }
                })
                .sum(),
        )
    }
}

/// Settles one fill of a liquidation order of `isolated` (RSK-21, RSK-22, RSK-25), in this
/// order: the realized profit to the margin or the loss from it, the trading fee from it, the
/// fund covering what the margin could not pay; then, when the fill closes the position, the
/// liquidation fee (`fee_bps` of the notional closed at the fill price, at most what is left) and
/// the rest of the margin to the fund. A fill that leaves size (a partial stage, or an IOC
/// remainder) keeps what is left in the position margin and pays no liquidation fee.
/// `insurance_balance` is the fund before the fill, for the shortfall.
///
/// # Errors
/// [`RiskError::NoPosition`], [`RiskError::NotClosing`] for a fill larger than the position,
/// [`RiskError::ZeroSize`], [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
pub fn settle_liquidation_fill(
    isolated: &Isolated,
    units: ContractUnits,
    fill: LiquidationFill,
    fee_bps: u32,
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
    let mut flows = Flows {
        postings: Vec::new(),
        avail: isolated.margin.minor().max(0),
        covers: 0,
    };
    if r > 0 {
        flows.push(
            LiqAccount::Counterparty,
            LiqAccount::PositionMargin,
            r,
            LiqFlow::Profit,
        );
        flows.avail = flows.avail.checked_add(r).ok_or(RiskError::Overflow)?;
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
    let mut inflow: i128 = 0;
    if position.is_flat() {
        let avail = flows.avail;
        let fee = fee_on(units.value(fill.price, fill.size)?, fee_bps)?
            .minor()
            .min(avail);
        flows.push(
            LiqAccount::PositionMargin,
            LiqAccount::Insurance,
            fee,
            LiqFlow::LiquidationFee,
        );
        flows.push(
            LiqAccount::PositionMargin,
            LiqAccount::Insurance,
            avail - fee,
            LiqFlow::Remainder,
        );
        inflow = avail;
        flows.avail = 0;
    }
    let Flows {
        postings,
        avail,
        covers,
    } = flows;
    let delta = inflow.checked_sub(covers).ok_or(RiskError::Overflow)?;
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
            margin: Amount::from_minor(avail),
            leverage: isolated.leverage,
        },
        realized_pnl: effect.realized_pnl,
        postings,
        insurance_delta: Amount::from_minor(delta),
        shortfall: Amount::from_minor(shortfall),
    })
}

/// The postings of one liquidation fill as they are built: what is left of the margin and what the
/// fund covered so far.
struct Flows {
    postings: Vec<LiqPosting>,
    avail: i128,
    covers: i128,
}

impl Flows {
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

    /// Pays `owed` to `to` from the margin, the fund covering what the margin lacks.
    fn pay(
        &mut self,
        owed: i128,
        to: LiqAccount,
        flow: LiqFlow,
        cover: LiqFlow,
    ) -> Result<(), RiskError> {
        let paid = owed.min(self.avail).max(0);
        let rest = owed.max(0) - paid;
        self.push(LiqAccount::PositionMargin, to, paid, flow);
        self.push(LiqAccount::Insurance, to, rest, cover);
        self.avail -= paid;
        self.covers = self.covers.checked_add(rest).ok_or(RiskError::Overflow)?;
        Ok(())
    }
}
