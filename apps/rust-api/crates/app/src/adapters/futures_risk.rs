//! `oxb_mod_futures` reaches the position and margin math of `oxb_engine_risk` (FUT-5, FUT-9,
//! RSK-2..13) through its `Risk` port (ENG-581, ENG-583): the module's integer types in, the
//! engine's rules out, each refusal mapped to its API code.

use oxb_engine_matching::{MemberId, OrderId, RestingOrder, Seq};
use oxb_engine_risk::{
    Amount, Bracket, ContractUnits, Direction, Isolated, Leverage, LiqAccount as EngineLiqAccount,
    LiquidationFill as EngineLiquidationFill, Lots, MarginTiers, OrderRequest, Position, RiskError,
    Side as EngineSide, Ticks, adl_quintile, adl_ranking, check_order, order_margin,
    reduce_only_excess, settle_cross_liquidation_fill, settle_liquidation_fill,
};
use oxb_kernel_core::{AppError, FieldError, codes};
use oxb_mod_futures::app::Risk;
use oxb_mod_futures::domain::{
    Admission, Figures, FillEffect, LiqAccount, LiqMove, LiquidationFill, LiquidationSettled,
    MarginOrder, PositionState, RestingReduceOnly, RiskSpec, Side,
};

/// The risk engine as the futures module's [`Risk`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FuturesRisk;

/// A refusal of the engine as its API error (FUT-9, RSK-7, RSK-10, RSK-11).
fn refused(e: RiskError) -> AppError {
    match e {
        RiskError::InsufficientMargin => AppError::bad_request(
            codes::INSUFFICIENT_MARGIN,
            "free collateral or margin does not cover the request",
        ),
        RiskError::LeverageTooHigh => AppError::bad_request(
            codes::LEVERAGE_TOO_HIGH,
            "leverage above the max of the position's bracket",
        ),
        RiskError::ReduceOnlyRejected => AppError::bad_request(
            codes::REDUCE_ONLY_REJECTED,
            "a reduce-only order must reduce the open position",
        ),
        RiskError::NoPosition => {
            AppError::conflict(codes::NO_POSITION, "no open position on this market")
        }
        RiskError::InvalidLeverage => {
            AppError::validation([FieldError::new("body.leverage", "at least 1")])
        }
        other => AppError::internal(format!("risk: {other}")),
    }
}

fn side(s: Side) -> EngineSide {
    match s {
        Side::Buy => EngineSide::Buy,
        Side::Sell => EngineSide::Sell,
    }
}

pub(crate) fn units(spec: &RiskSpec) -> Result<ContractUnits, AppError> {
    ContractUnits::new(spec.quote_per_tick_lot).map_err(refused)
}

/// The market's tier table as the engine's (RSK-6, RSK-50); a stored table that breaks RSK-6 is
/// an internal error.
pub(crate) fn tiers(spec: &RiskSpec) -> Result<MarginTiers, AppError> {
    let brackets = spec
        .brackets
        .iter()
        .map(|b| {
            Ok(Bracket {
                notional_cap: b.notional_cap.map(Amount::from_minor),
                max_leverage: Leverage::new(b.max_leverage).map_err(refused)?,
                mmr_bps: b.mmr_bps,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    MarginTiers::new(brackets).map_err(refused)
}

fn position(p: &PositionState) -> Result<Position, AppError> {
    let direction = if p.size < 0 {
        Direction::Short
    } else {
        Direction::Long
    };
    Position::restore(direction, Lots(p.lots()), Amount::from_minor(p.entry_value)).map_err(refused)
}

pub(crate) fn isolated(p: &PositionState) -> Result<Isolated, AppError> {
    Ok(Isolated {
        position: position(p)?,
        margin: Amount::from_minor(p.margin),
        leverage: Leverage::new(p.leverage).map_err(refused)?,
    })
}

pub(crate) fn signed(p: &Position) -> Result<i64, AppError> {
    let size = i64::try_from(p.size().0).map_err(AppError::internal)?;
    Ok(match p.direction() {
        Some(Direction::Short) => -size,
        _ => size,
    })
}

impl Risk for FuturesRisk {
    fn admit(
        &self,
        spec: &RiskSpec,
        p: &PositionState,
        order: &MarginOrder,
        free: i128,
    ) -> Result<Admission, AppError> {
        let pos = position(p)?;
        let lots = if order.reduce_only {
            match p.side() {
                Some(s) if s != order.side => order.lots.min(p.lots()),
                _ => return Err(refused(RiskError::ReduceOnlyRejected)),
            }
        } else {
            order.lots
        };
        let margin = check_order(
            &tiers(spec)?,
            units(spec)?,
            &pos,
            &OrderRequest {
                side: side(order.side),
                price: Ticks(order.ticks),
                size: Lots(lots),
                leverage: Leverage::new(p.leverage).map_err(refused)?,
                taker_fee_bps: spec.taker_fee_bps,
                reduce_only: order.reduce_only,
            },
            Amount::from_minor(free.max(0)),
        )
        .map_err(refused)?;
        Ok(Admission {
            lots,
            hold: margin.total().map_err(refused)?.minor(),
        })
    }

    fn fill(
        &self,
        spec: &RiskSpec,
        p: &PositionState,
        s: Side,
        ticks: u64,
        lots: u64,
    ) -> Result<FillEffect, AppError> {
        let mut pos = position(p)?;
        let effect = pos
            .apply_fill(units(spec)?, side(s), Ticks(ticks), Lots(lots))
            .map_err(refused)?;
        Ok(FillEffect {
            closed: effect.closed.0,
            opened: effect.opened.0,
            realized_pnl: effect.realized_pnl.minor(),
            size: signed(&pos)?,
            entry_value: pos.entry_value().minor(),
        })
    }

    fn set_leverage(
        &self,
        spec: &RiskSpec,
        p: &PositionState,
        mark: u64,
        leverage: u32,
        free: i128,
    ) -> Result<i128, AppError> {
        let mut iso = isolated(p)?;
        let change = iso
            .set_leverage(
                &tiers(spec)?,
                units(spec)?,
                Ticks(mark),
                Leverage::new(leverage).map_err(refused)?,
                Amount::from_minor(free.max(0)),
            )
            .map_err(refused)?;
        Ok(change.margin_added.minor())
    }

    fn removable(&self, spec: &RiskSpec, p: &PositionState, mark: u64) -> Result<i128, AppError> {
        Ok(isolated(p)?
            .removable_margin(units(spec)?, Ticks(mark))
            .map_err(refused)?
            .minor())
    }

    fn figures(&self, spec: &RiskSpec, p: &PositionState, mark: u64) -> Result<Figures, AppError> {
        let iso = isolated(p)?;
        let (tiers, units) = (tiers(spec)?, units(spec)?);
        let ratio = iso
            .margin_ratio(&tiers, units, Ticks(mark))
            .map_err(refused)?;
        Ok(Figures {
            notional: iso
                .position
                .notional(units, Ticks(mark))
                .map_err(refused)?
                .minor(),
            unrealized_pnl: iso
                .position
                .unrealized_pnl(units, Ticks(mark))
                .map_err(refused)?
                .minor(),
            maintenance_margin: ratio.maintenance.minor(),
            margin_ratio_bps: ratio.bps(),
            liquidation_ticks: iso
                .liquidation_price(&tiers, units)
                .map_err(refused)?
                .map(|t| t.0),
            bankruptcy_ticks: iso.bankruptcy_price(units).map_err(refused)?.map(|t| t.0),
        })
    }

    fn order_margin(
        &self,
        spec: &RiskSpec,
        p: &PositionState,
        order: &MarginOrder,
        leverage: u32,
    ) -> Result<i128, AppError> {
        let margin = order_margin(
            units(spec)?,
            &position(p)?,
            &OrderRequest {
                side: side(order.side),
                price: Ticks(order.ticks),
                size: Lots(order.lots),
                leverage: Leverage::new(leverage).map_err(refused)?,
                taker_fee_bps: spec.taker_fee_bps,
                reduce_only: order.reduce_only,
            },
        )
        .map_err(refused)?;
        Ok(margin.total().map_err(refused)?.minor())
    }

    fn settle_liquidation(
        &self,
        spec: &RiskSpec,
        p: &PositionState,
        fill: &LiquidationFill,
    ) -> Result<LiquidationSettled, AppError> {
        let engine_fill = EngineLiquidationFill {
            price: Ticks(fill.ticks),
            size: Lots(fill.lots),
            trading_fee: Amount::from_minor(fill.trading_fee),
        };
        let fund = Amount::from_minor(fill.insurance_balance);
        // a cross position (RSK-51): the wallet pays before the fund
        let s = match fill.wallet {
            Some(wallet) => settle_cross_liquidation_fill(
                &isolated(p)?,
                units(spec)?,
                engine_fill,
                fill.fee_bps,
                Amount::from_minor(wallet),
                fund,
            ),
            None => settle_liquidation_fill(
                &isolated(p)?,
                units(spec)?,
                engine_fill,
                fill.fee_bps,
                fund,
            ),
        }
        .map_err(refused)?;
        let account = |a: EngineLiqAccount| match a {
            EngineLiqAccount::PositionMargin => LiqAccount::PositionMargin,
            EngineLiqAccount::Counterparty => LiqAccount::Counterparty,
            EngineLiqAccount::Fees => LiqAccount::Fees,
            EngineLiqAccount::Insurance => LiqAccount::Insurance,
            EngineLiqAccount::Wallet => LiqAccount::Wallet,
        };
        Ok(LiquidationSettled {
            size: signed(&s.after.position)?,
            entry_value: s.after.position.entry_value().minor(),
            margin: s.after.margin.minor(),
            realized_pnl: s.realized_pnl.minor(),
            moves: s
                .postings
                .iter()
                .map(|m| LiqMove {
                    from: account(m.from),
                    to: account(m.to),
                    amount: m.amount.minor(),
                })
                .collect(),
            shortfall: s.shortfall.minor(),
        })
    }

    fn adl_quintiles(
        &self,
        spec: &RiskSpec,
        positions: &[PositionState],
        mark: u64,
    ) -> Result<Vec<u8>, AppError> {
        let units = units(spec)?;
        let mut out = vec![0; positions.len()];
        // one queue per direction (RSK-52)
        for long in [true, false] {
            let side: Vec<(usize, Isolated)> = positions
                .iter()
                .enumerate()
                .filter(|(_, p)| p.size != 0 && (p.size > 0) == long)
                .map(|(i, p)| Ok((i, isolated(p)?)))
                .collect::<Result<_, AppError>>()?;
            let ranked = adl_ranking(side, units, Ticks(mark)).map_err(refused)?;
            for (place, (i, _, _)) in ranked.iter().enumerate() {
                if let Some(q) = out.get_mut(*i) {
                    *q = adl_quintile(place, ranked.len());
                }
            }
        }
        Ok(out)
    }

    fn reduce_only_excess(
        &self,
        p: &PositionState,
        orders: &[RestingReduceOnly],
    ) -> Result<Vec<u64>, AppError> {
        // one member: the member id only groups the orders
        let member = MemberId(0);
        let resting: Vec<RestingOrder> = orders
            .iter()
            .enumerate()
            .map(|(i, o)| RestingOrder {
                id: OrderId(o.id),
                member,
                side: side(o.side),
                price: Ticks(1),
                remaining: Lots(o.remaining),
                seq: Seq(u64::try_from(i).unwrap_or(u64::MAX)),
            })
            .collect();
        Ok(reduce_only_excess(&position(p)?, member, &resting)
            .into_iter()
            .filter_map(|c| match c {
                oxb_engine_matching::Command::Cancel { id, .. } => Some(id.0),
                _ => None,
            })
            .collect())
    }
}
