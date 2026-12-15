//! `previewFuturesOrder` (FUT-27, FUT-28): a read-only quote of what `placeFuturesOrder` would
//! hold, with the leverage change it performs first and percentage sizing. It writes nothing: no
//! order, hold, ledger entry, position or mode row, setting or engine command.

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, codes};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::UseCases;
use super::gateway::{position_of, risk_spec};
use super::place_futures_order::hedge_request;
use crate::domain::position::fee_on;
use crate::domain::{
    MarginOrder, Market, OrderRequest, PositionSide, PositionState, RiskSpec, WorkingType, errors,
};
use crate::infra::{self, OrderScope};

/// The refusal code of a draft with no executable size (0 %, or not one whole lot affordable).
pub const NO_AFFORDABLE_SIZE: &str = "NO_AFFORDABLE_SIZE";

/// What `previewFuturesOrder` returns. Amounts are in the settle asset, quantities in base units.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewFuturesOrder {
    pub eligible: bool,
    /// The problem code of a refusal, or [`NO_AFFORDABLE_SIZE`].
    pub refusal_code: Option<String>,
    /// The asked quantity; absent for a percentage.
    pub requested_quantity: Option<Decimal>,
    pub admitted_quantity: Decimal,
    pub opening_quantity: Decimal,
    pub reducing_quantity: Decimal,
    pub initial_margin: Decimal,
    pub fee_reserve: Decimal,
    pub attached_reserve: Decimal,
    pub leverage_top_up: Decimal,
    /// Net change of the re-held open orders' holds, signed.
    pub leverage_rehold: Decimal,
    /// The order's own holds: initial margin, fee reserve and attached reserves.
    pub total_required: Decimal,
    pub available_before: Decimal,
    /// Free collateral after the hypothetical leverage change, before the order's holds.
    pub available_after: Decimal,
    /// The price the hold uses (the order price or the slippage cap).
    pub price: Option<Decimal>,
    pub calculated_at: DateTime<Utc>,
}

/// What `previewFuturesOrder` takes.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewFuturesOrderInput {
    pub member_id: Uuid,
    pub symbol: String,
    /// The draft; its `quantity` is the asked size unless `quantity_percent` is given.
    pub request: OrderRequest,
    /// 0..=100 instead of a quantity.
    pub quantity_percent: Option<u8>,
    pub leverage: u32,
    pub position_side: Option<PositionSide>,
}

/// The cost of one candidate size, minor units.
#[derive(Debug, Clone, Copy)]
struct Cost {
    lots: u64,
    ticks: u64,
    hold: i128,
    fee: i128,
    attached: i128,
}

impl Cost {
    fn total(self) -> i128 {
        self.hold.saturating_add(self.attached)
    }
}

/// The captured inputs of one preview.
struct Inputs<'a> {
    market: &'a Market,
    spec: RiskSpec,
    /// The position the order trades, at the requested leverage.
    position: PositionState,
    /// Free collateral after the leverage change.
    free: i128,
    request: &'a OrderRequest,
    reference: Option<Decimal>,
}

/// A business refusal is an answer, not an error.
fn refusal_code(e: &AppError) -> Option<&'static str> {
    const CODES: [&str; 11] = [
        codes::INVALID_TICK,
        codes::INVALID_LOT,
        codes::MIN_NOTIONAL,
        codes::PRICE_BAND,
        codes::MARKET_HALTED,
        codes::MARKET_REDUCE_ONLY,
        codes::NO_MARK_PRICE,
        codes::REDUCE_ONLY_REJECTED,
        codes::LEVERAGE_TOO_HIGH,
        codes::INSUFFICIENT_MARGIN,
        codes::WOULD_IMMEDIATELY_TRIGGER,
    ];
    CODES.into_iter().find(|c| *c == e.code())
}

impl Inputs<'_> {
    /// The holds of `lots` of the draft: the admission of FUT-9 against `free` and the attached
    /// TP/SL holds of FUT-8.
    fn cost(&self, risk: &dyn super::Risk, lots: u64, free: i128) -> Result<Cost, AppError> {
        let r = self.request;
        let ticks = r.margin_ticks(self.market, self.reference)?;
        let admitted = risk.admit(
            &self.spec,
            &self.position,
            &MarginOrder {
                side: r.side,
                ticks,
                lots,
                reduce_only: r.is_reduce_only(),
            },
            free,
        )?;
        let value = self.value(ticks, admitted.lots)?;
        let fee = fee_on(value, self.market.taker_fee_bps)
            .ok_or_else(|| AppError::internal("futures: fee overflow"))?;
        let mut attached = 0_i128;
        for stop in [r.take_profit_price, r.stop_loss_price]
            .into_iter()
            .flatten()
        {
            let stop = self.market.ticks(stop).ok_or_else(|| {
                errors::order_filter(codes::INVALID_TICK, "price is not on the tick size")
            })?;
            let cap = self
                .market
                .market_cap(r.side.opposite(), self.market.price(stop))
                .ok_or_else(errors::order_too_large)?;
            let v = self.value(cap, lots)?;
            attached += fee_on(v, self.market.taker_fee_bps)
                .ok_or_else(|| AppError::internal("futures: fee overflow"))?;
        }
        Ok(Cost {
            lots: admitted.lots,
            ticks,
            hold: admitted.hold,
            fee,
            attached,
        })
    }

    fn value(&self, ticks: u64, lots: u64) -> Result<u128, AppError> {
        self.market
            .spec()
            .map_err(|e| AppError::internal(format!("{}: {e}", self.market.symbol)))?
            .value(ticks, lots)
            .ok_or_else(errors::order_too_large)
    }
}

impl UseCases {
    /// Quotes an order draft (FUT-27, FUT-28): the leverage change the submission performs first
    /// (RSK-10: top-ups of every affected side, re-holds of the open orders), then the order's
    /// holds at the admitted size. With a percentage the size is the largest whole lot whose
    /// holds fit the budget (opening) or the same fraction of the reducible position (closing).
    /// Nothing is written or reserved; a refusal answers `eligible` false.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, `VALIDATION_FAILED`, a database error.
    pub async fn preview_futures_order(
        &self,
        input: PreviewFuturesOrderInput,
    ) -> Result<PreviewFuturesOrder, AppError> {
        let market = self.market(&input.symbol).await?;
        // the funds a refusal answers with, set as soon as they are read (FUT-27)
        let mut funds = None;
        let mut answer = self.quote(&input, &market, &mut funds).await;
        // the snapshot may lose a race with the creation of the member's wallet row (a
        // serialization failure or a unique violation): a new attempt sees that row. Any other
        // failure is not repeated.
        for _ in 0..2 {
            if !matches!(&answer, Err(e) if oxb_kernel_db::is_lost_race(e)) {
                break;
            }
            funds = None;
            answer = self.quote(&input, &market, &mut funds).await;
        }
        match answer {
            Ok(quote) => Ok(quote),
            Err(e) => match refusal_code(&e) {
                Some(code) => Ok(self.empty_quote(&input, &market, code, funds)),
                None => Err(e),
            },
        }
    }

    fn empty_quote(
        &self,
        input: &PreviewFuturesOrderInput,
        market: &Market,
        code: &str,
        funds: Option<(i128, i128)>,
    ) -> PreviewFuturesOrder {
        let zero = market.amount(0);
        let (before, after) =
            funds.map_or((zero, zero), |(b, a)| (market.amount(b), market.amount(a)));
        PreviewFuturesOrder {
            eligible: false,
            refusal_code: Some(code.to_owned()),
            requested_quantity: input.request.quantity,
            admitted_quantity: Decimal::ZERO,
            opening_quantity: Decimal::ZERO,
            reducing_quantity: Decimal::ZERO,
            initial_margin: zero,
            fee_reserve: zero,
            attached_reserve: zero,
            leverage_top_up: zero,
            leverage_rehold: zero,
            total_required: zero,
            available_before: before,
            available_after: after,
            price: None,
            calculated_at: self.clock.now(),
        }
    }

    /// The refusal `placeFuturesOrder` gives a second take-profit or stop-loss on one position
    /// side (`VALIDATION_FAILED` on `body.type`, FUT-8); placement checks it after the filters and
    /// before the margin admission, and so does the preview.
    fn duplicate_tp_sl(
        &self,
        input: &PreviewFuturesOrderInput,
        market: &Market,
        funds: (i128, i128),
    ) -> PreviewFuturesOrder {
        self.empty_quote(input, market, codes::VALIDATION_FAILED, Some(funds))
    }

    /// FUT-9: `WOULD_IMMEDIATELY_TRIGGER` when the stop of a conditional order is already
    /// reached by the newest price of the one it watches. Placement refuses it after the filters
    /// and before the margin admission, so the preview does too.
    fn refuse_before_sizing(
        &self,
        request: &OrderRequest,
        stop: Option<u64>,
        (mark, last): (Option<u64>, Option<u64>),
    ) -> Result<(), AppError> {
        if let (Some(stop), Some(working)) = (stop, request.watching()) {
            let price = match working {
                WorkingType::Mark => mark,
                WorkingType::Last => last,
            };
            if price.is_some_and(|p| request.order_type.fires(request.side, p, stop)) {
                return Err(errors::would_immediately_trigger());
            }
        }
        Ok(())
    }

    async fn quote(
        &self,
        input: &PreviewFuturesOrderInput,
        market: &Market,
        funds_out: &mut Option<(i128, i128)>,
    ) -> Result<PreviewFuturesOrder, AppError> {
        let spec = risk_spec(market)?;
        let mut request = input.request.clone();
        // one captured set of inputs (FUT-28): every database read below runs in one snapshot
        // transaction, which is rolled back once the state is read
        let mut tx = self.db.begin().await?;
        infra::read_snapshot(&mut tx).await?;
        let dual_side = infra::hedge::dual_side_in(&mut tx, input.member_id).await?;
        // the funds first, so every refusal below answers with them (FUT-27)
        let before = self
            .funds
            .available(&mut tx, input.member_id, market.settle_asset_id)
            .await?;
        *funds_out = Some((before, before));
        let side = hedge_request(&mut request, dual_side, input.position_side)?;
        request.require_stop_price()?;
        Self::ensure_trading(market, request.is_reduce_only())?;
        // the prices are read once, so the sizing, the margin and the trigger verdict agree
        let mark = self.feeds.mark(&market.symbol).await?;
        let last = market.last_price.and_then(|p| market.ticks(p));
        let reference = mark.or(last).map(|t| market.price(t));

        let default_leverage = market.default_leverage();
        let sides: &[PositionSide] = if dual_side {
            &[PositionSide::Long, PositionSide::Short]
        } else {
            &[PositionSide::Both]
        };
        let mut order_position = PositionState::flat(default_leverage);
        let mut one_way = None;
        let mut top_up = 0_i128;
        for &s in sides {
            let mut position =
                match infra::position_on(tx.conn(), input.member_id, &market.symbol, s.as_str())
                    .await?
                {
                    Some(row) => position_of(&row)?,
                    None => PositionState::flat(default_leverage),
                };
            let mark = if position.size == 0 {
                0
            } else {
                mark.or(last).ok_or_else(errors::no_mark_price)?
            };
            // RSK-10: each side checked and topped up from what the previous sides left
            let added =
                self.risk
                    .set_leverage(&spec, &position, mark, input.leverage, before - top_up)?;
            top_up += added;
            *funds_out = Some((before, before - top_up));
            position.leverage = input.leverage;
            position.margin += added;
            if s == side {
                order_position = position;
            }
            if !s.is_hedge() {
                one_way = Some(position);
            }
        }
        // the open orders re-held at the new leverage, in id order, release then hold
        let mut open = infra::orders(
            tx.conn(),
            input.member_id,
            Some(&market.symbol),
            OrderScope::Open,
            None,
            1000,
        )
        .await?;
        open.sort_by_key(|o| o.id);
        // FUT-8: a second take-profit or stop-loss on one position side is refused on placement
        let duplicate_tp_sl = request.order_type.is_tp_sl()
            && infra::has_position_tp_sl(
                &mut tx,
                input.member_id,
                &market.symbol,
                request.order_type.as_str(),
                side.as_str(),
            )
            .await?;
        tx.rollback().await?;
        let rehold_against = one_way.unwrap_or_else(|| PositionState::flat(input.leverage));
        let mut running = before - top_up;
        let mut rehold = 0_i128;
        for order in &open {
            let Some((required, left)) =
                self.rehold_need(&spec, market, order, &rehold_against, input.leverage)?
            else {
                continue;
            };
            if required != left {
                running += left;
                if required > running {
                    *funds_out = Some((before, before - top_up));
                    return Err(errors::open_orders_not_covered());
                }
                running -= required;
                rehold += required - left;
            }
        }
        let free = running;
        *funds_out = Some((before, free));
        let funds = (before, free);
        let inputs = Inputs {
            market,
            spec,
            position: order_position,
            free,
            request: &request,
            reference,
        };

        let lots = match input.quantity_percent {
            None => {
                let q = request.quantity.ok_or_else(|| {
                    oxb_kernel_core::validate::invalid("body.quantity", "required")
                })?;
                // the filters of FUT-11 run on the asked size
                request.check(market, reference)?;
                market.lots(q).ok_or_else(|| {
                    errors::order_filter(codes::INVALID_LOT, "quantity is off the step size")
                })?
            }
            Some(percent) => match self.percent_lots(&inputs, percent)? {
                Some(lots) => lots,
                None => {
                    // no size fits, but a stop that is already reached or a second TP/SL is
                    // refused first, as placement does: judge one lot
                    let mut one = request.clone();
                    one.quantity = Some(market.quantity(1));
                    if let Ok(checked) = one.check(market, reference) {
                        self.refuse_before_sizing(&one, checked.stop_ticks, (mark, last))?;
                    }
                    if duplicate_tp_sl {
                        return Ok(self.duplicate_tp_sl(input, market, funds));
                    }
                    return Ok(self.empty_quote(input, market, NO_AFFORDABLE_SIZE, Some(funds)));
                }
            },
        };
        // the final cost is always recomputed at the selected size
        let mut sized = request.clone();
        sized.quantity = Some(market.quantity(lots));
        let checked = sized.check(market, reference);
        if input.quantity_percent.is_some()
            && matches!(&checked, Err(e) if e.code() == codes::MIN_NOTIONAL)
        {
            return Ok(self.empty_quote(input, market, NO_AFFORDABLE_SIZE, Some(funds)));
        }
        let checked = checked?;
        self.refuse_before_sizing(&sized, checked.stop_ticks, (mark, last))?;
        if duplicate_tp_sl {
            return Ok(self.duplicate_tp_sl(input, market, funds));
        }
        // the funds are compared below, so a shortfall still answers with its figures
        let cost = inputs.cost(self.risk.as_ref(), checked.lots, i128::MAX / 4);
        let cost = match cost {
            Ok(c) => c,
            Err(e) => {
                return match refusal_code(&e) {
                    Some(code) => Ok(self.empty_quote(input, market, code, Some(funds))),
                    None => Err(e),
                };
            }
        };
        let eligible = cost.total() <= free;
        let (reducing, opening) = split(&inputs.position, &sized, cost.lots);
        let m = |minor: i128| market.amount(minor);
        Ok(PreviewFuturesOrder {
            eligible,
            refusal_code: (!eligible).then(|| codes::INSUFFICIENT_MARGIN.to_owned()),
            requested_quantity: input.request.quantity,
            admitted_quantity: market.quantity(cost.lots),
            opening_quantity: market.quantity(opening),
            reducing_quantity: market.quantity(reducing),
            initial_margin: m(cost.hold - cost.fee),
            fee_reserve: m(cost.fee),
            attached_reserve: m(cost.attached),
            leverage_top_up: m(top_up),
            leverage_rehold: m(rehold),
            total_required: m(cost.total()),
            available_before: m(before),
            available_after: m(free),
            price: Some(market.price(cost.ticks)),
            calculated_at: self.clock.now(),
        })
    }

    /// The lots of a percentage (FUT-28): of the reducible position for a closing order, else the
    /// largest whole lot whose holds fit `free × percent / 100`. `None`: no executable size.
    fn percent_lots(&self, inputs: &Inputs<'_>, percent: u8) -> Result<Option<u64>, AppError> {
        let percent = i128::from(percent.min(100));
        let r = inputs.request;
        if r.is_reduce_only() {
            // only the opposite side of the position can be reduced
            if inputs.position.side() != Some(r.side.opposite()) {
                return Err(errors::reduce_only_rejected());
            }
            let lots =
                u128::from(inputs.position.lots()) * u128::try_from(percent).unwrap_or(0) / 100;
            return Ok(u64::try_from(lots).ok().filter(|l| *l > 0));
        }
        let budget = inputs.free.max(0).saturating_mul(percent) / 100;
        if budget <= 0 {
            return Ok(None);
        }
        // `fits`: the holds at `lots` are within the budget; refusals of size (tier, overflow)
        // count as not fitting, so the predicate only turns false as the size grows
        let fits = |lots: u64| {
            inputs
                .cost(self.risk.as_ref(), lots, i128::MAX / 4)
                .is_ok_and(|c| c.total() <= budget)
        };
        if !fits(1) {
            return Ok(None);
        }
        let (mut lo, mut hi) = (1_u64, 2_u64);
        while hi < (1 << 62) && fits(hi) {
            lo = hi;
            hi = hi.saturating_mul(2);
        }
        // at the cap the bound itself may still fit: it is then the largest size tried
        if hi >= (1 << 62) && fits(hi) {
            return Ok(Some(hi));
        }
        // lo fits, hi does not: the largest fitting size is in [lo, hi)
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if fits(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(Some(lo))
    }
}

/// The lots of an order that close `position` and those that open (RSK-7): a reduce-only order
/// only closes, else the lots past the opposite position open.
fn split(position: &PositionState, request: &OrderRequest, lots: u64) -> (u64, u64) {
    if request.is_reduce_only() {
        return (lots, 0);
    }
    match position.side() {
        Some(s) if s != request.side => {
            let closing = lots.min(position.lots());
            (closing, lots - closing)
        }
        _ => (0, lots),
    }
}
