//! RSK-40 table tests: `PnL`, margin, liquidation and bankruptcy prices, liquidation settlement and
//! stages, funding rate and payments, against hand-computed cases (futures.md "Worked margin
//! examples", RSK-2..13, RSK-20..27, RSK-30..33, FUT-10). Integer money only (EXC-10).
//!
//! Units of the worked examples: `BTCUSDTPERP`, tick 0.1, step 0.001, USDT scale 6, so one lot at
//! one tick is `0.1 × 0.001 × 10⁶ = 100` minor units; 1 BTC = 1 000 lots, 50 000 USDT = 500 000
//! ticks, and 1 USDT = 1 000 000 minor units.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::uninlined_format_args,
    clippy::assert_is_empty,
    clippy::match_wildcard_for_single_variants
)]

use std::collections::BTreeMap;

use oxb_engine_matching::{
    Command, MarketAmount, OrderId, OrderKind, RestingOrder, Seq, TimeInForce,
};
use oxb_engine_risk::{
    Admission, Admitted, Amount, Bracket, Conditional, ContractUnits, Direction, Execution,
    Isolated, LIQUIDATION_ORDER_BIT, Leverage, LiqAccount, LiqFlow, LiquidationConfig,
    LiquidationFill, LiquidationStage, Liquidator, Lots, MarginTiers, MemberId, OrderRequest,
    OrderSize, PerpOrder, PerpOrderKind, Position, PositionBook, PriceTick, RiskError, Side, Ticks,
    TriggerAction, TriggerBook, TriggerCancel, TriggerKind, WorkingType, admit_order, check_order,
    fee_on, free_collateral, order_margin, reduce_only_excess, settle_liquidation_fill,
};

/// One USDT in minor units.
const USDT: i128 = 1_000_000;
/// Lots of one BTC.
const BTC: u64 = 1_000;

fn units() -> ContractUnits {
    ContractUnits::new(100).unwrap()
}

/// USDT price in ticks of 0.1: `usdt_tenths` is the price × 10.
fn px(usdt_tenths: u64) -> Ticks {
    Ticks(usdt_tenths)
}

fn usdt(n: i128) -> Amount {
    Amount::from_minor(n * USDT)
}

fn lev(x: u32) -> Leverage {
    Leverage::new(x).unwrap()
}

/// One bracket 20× / MMR 0.5 % (FUT-1, RSK-6).
fn tiers() -> MarginTiers {
    MarginTiers::single(lev(20), 50).unwrap()
}

fn long(lots: u64, at: Ticks) -> Position {
    let mut p = Position::FLAT;
    p.apply_fill(units(), Side::Buy, at, Lots(lots)).unwrap();
    p
}

fn short(lots: u64, at: Ticks) -> Position {
    let mut p = Position::FLAT;
    p.apply_fill(units(), Side::Sell, at, Lots(lots)).unwrap();
    p
}

/// A long or short of 1 BTC at 50 000 at 10×, margin 5 000 (the worked examples).
fn iso(position: Position, margin_usdt: i128, leverage: u32) -> Isolated {
    Isolated {
        position,
        margin: usdt(margin_usdt),
        leverage: lev(leverage),
    }
}

// ---------------------------------------------------------------------------------------------
// PnL (RSK-2, RSK-4, RSK-5)
// ---------------------------------------------------------------------------------------------

#[test]
fn pnl_partial_close_of_a_long_realizes_the_closed_share() {
    // long 1 BTC at 50 000, sell 0.4 BTC at 51 000: 0.4 × 1 000 = 400 USDT
    let mut p = long(BTC, px(500_000));
    let e = p
        .apply_fill(units(), Side::Sell, px(510_000), Lots(400))
        .unwrap();
    assert_eq!((e.closed, e.opened), (Lots(400), Lots(0)));
    assert_eq!(e.realized_pnl, usdt(400));
    assert_eq!(e.entry_value_closed, usdt(20_000));
    assert_eq!(p.size(), Lots(600));
    assert_eq!(p.entry_value(), usdt(30_000));
    assert_eq!(p.direction(), Some(Direction::Long));
}

#[test]
fn pnl_unrealized_long_and_short_at_mark() {
    // RSK-2: size × (mark − entry) for a long, size × (entry − mark) for a short
    let u = units();
    assert_eq!(
        long(BTC, px(500_000))
            .unrealized_pnl(u, px(490_000))
            .unwrap(),
        usdt(-1_000)
    );
    assert_eq!(
        short(BTC, px(500_000))
            .unrealized_pnl(u, px(490_000))
            .unwrap(),
        usdt(1_000)
    );
    assert_eq!(
        Position::FLAT.unrealized_pnl(u, px(490_000)).unwrap(),
        Amount::ZERO
    );
    assert_eq!(
        long(BTC, px(500_000)).notional(u, px(490_000)).unwrap(),
        usdt(49_000)
    );
    assert_eq!(
        long(BTC, px(500_000)).unrealized_pnl(u, Ticks(0)),
        Err(RiskError::ZeroPrice)
    );
}

#[test]
fn pnl_entry_value_shares_round_against_the_member() {
    // one minor unit per tick-lot; long 3 lots bought at 100, 101, 101 → entry value 302
    let u = ContractUnits::new(1).unwrap();
    let mut p = Position::FLAT;
    for t in [100, 101, 101] {
        p.apply_fill(u, Side::Buy, Ticks(t), Lots(1)).unwrap();
    }
    assert_eq!(p.entry_value(), Amount::from_minor(302));
    // a long removes ⌈302 / 3⌉ = 101: realized 100 − 101
    let a = p.apply_fill(u, Side::Sell, Ticks(100), Lots(1)).unwrap();
    assert_eq!(a.realized_pnl, Amount::from_minor(-1));
    // the full close removes the rest (201): realized 200 − 201
    let b = p.apply_fill(u, Side::Sell, Ticks(100), Lots(2)).unwrap();
    assert_eq!(b.realized_pnl, Amount::from_minor(-1));
    assert!(p.is_flat());
    // over the life: the exact cash flow 300 − 302
    assert_eq!(a.realized_pnl.minor() + b.realized_pnl.minor(), -2);

    // a short removes ⌊302 / 3⌋ = 100: realized 100 − 100, then 202 − 200
    let mut s = Position::FLAT;
    for t in [100, 101, 101] {
        s.apply_fill(u, Side::Sell, Ticks(t), Lots(1)).unwrap();
    }
    let a = s.apply_fill(u, Side::Buy, Ticks(100), Lots(1)).unwrap();
    let b = s.apply_fill(u, Side::Buy, Ticks(100), Lots(2)).unwrap();
    assert_eq!((a.realized_pnl.minor(), b.realized_pnl.minor()), (0, 2));
    assert!(s.is_flat());
}

#[test]
fn pnl_flip_realizes_only_the_closed_part_and_opens_at_the_fill_price() {
    // RSK-5: long 1 lot at 100, sell 3 at 110 → +10 realized, short 2 at 110
    let u = ContractUnits::new(1).unwrap();
    let mut p = Position::FLAT;
    p.apply_fill(u, Side::Buy, Ticks(100), Lots(1)).unwrap();
    let e = p.apply_fill(u, Side::Sell, Ticks(110), Lots(3)).unwrap();
    assert_eq!((e.closed, e.opened), (Lots(1), Lots(2)));
    assert_eq!(e.realized_pnl, Amount::from_minor(10));
    assert_eq!(p.direction(), Some(Direction::Short));
    assert_eq!(p.size(), Lots(2));
    assert_eq!(p.entry_value(), Amount::from_minor(220));
}

#[test]
fn pnl_same_direction_adds_size_and_entry_value_exactly() {
    let mut p = long(BTC, px(500_000));
    let e = p
        .apply_fill(units(), Side::Buy, px(520_000), Lots(BTC))
        .unwrap();
    assert_eq!(
        (e.closed, e.opened, e.realized_pnl),
        (Lots(0), Lots(BTC), Amount::ZERO)
    );
    assert_eq!(p.entry_value(), usdt(102_000));
    // entry price 51 000 = 510 000 ticks, display only
    assert_eq!(
        p.entry_price(units()).unwrap().unwrap(),
        oxb_kernel_money::Decimal::from(510_000)
    );
}

#[test]
fn pnl_zero_size_or_price_is_refused_and_leaves_the_position() {
    let mut p = long(BTC, px(500_000));
    let before = p;
    assert_eq!(
        p.apply_fill(units(), Side::Sell, px(1), Lots(0)),
        Err(RiskError::ZeroSize)
    );
    assert_eq!(
        p.apply_fill(units(), Side::Sell, Ticks(0), Lots(1)),
        Err(RiskError::ZeroPrice)
    );
    assert_eq!(p, before);
}

#[test]
fn pnl_trade_applies_both_sides_and_realized_sums_to_zero_when_flat() {
    let u = ContractUnits::new(7).unwrap();
    let mut book = PositionBook::new(u);
    let (a, b) = (MemberId(1), MemberId(2));
    let trade = |taker, side, price, size| oxb_engine_matching::Trade {
        maker_order: OrderId(1),
        maker_member: if taker == a { b } else { a },
        taker_order: OrderId(2),
        taker_member: taker,
        taker_side: side,
        price: Ticks(price),
        size: Lots(size),
        base: 0,
        quote: 0,
        maker_fee: oxb_engine_matching::Fee {
            asset: oxb_engine_matching::Asset::Quote,
            amount: 0,
        },
        taker_fee: oxb_engine_matching::Fee {
            asset: oxb_engine_matching::Asset::Quote,
            amount: 0,
        },
    };
    let mut realized = 0_i128;
    for (taker, side, price, size) in [
        (a, Side::Buy, 1_000, 3),
        (b, Side::Buy, 1_013, 1),
        (a, Side::Sell, 997, 5),
        (b, Side::Sell, 1_021, 3),
    ] {
        for c in book.apply_trade(&trade(taker, side, price, size)).unwrap() {
            realized += c.effect.realized_pnl.minor();
        }
    }
    assert!(
        book.is_empty(),
        "both flat: {:?}",
        book.iter().collect::<Vec<_>>()
    );
    assert_eq!(realized, 0, "RSK-4: realized PnL sums to zero once flat");
}

// ---------------------------------------------------------------------------------------------
// Margin (FUT-5, RSK-3, RSK-6, RSK-7, RSK-10..13): the worked examples
// ---------------------------------------------------------------------------------------------

fn request(side: Side, price: Ticks, lots: u64, leverage: u32, reduce_only: bool) -> OrderRequest {
    OrderRequest {
        side,
        price,
        size: Lots(lots),
        leverage: lev(leverage),
        taker_fee_bps: 10,
        reduce_only,
    }
}

#[test]
fn margin_order_margin_flat_buy() {
    // 50 000 / 10 + 50 000 × 0.10 % = 5 050
    let m = order_margin(
        units(),
        &Position::FLAT,
        &request(Side::Buy, px(500_000), BTC, 10, false),
    )
    .unwrap();
    assert_eq!(
        (m.opening, m.initial, m.fee),
        (Lots(BTC), usdt(5_000), usdt(50))
    );
    assert_eq!(m.total().unwrap(), usdt(5_050));
}

#[test]
fn margin_order_margin_against_a_short_counts_the_opening_lots_only() {
    // 1.5 BTC buy against a 1 BTC short: 0.5 opens, 25 000 / 10 + 75 000 × 0.10 % = 2 575
    let m = order_margin(
        units(),
        &short(BTC, px(500_000)),
        &request(Side::Buy, px(500_000), 1_500, 10, false),
    )
    .unwrap();
    assert_eq!(m.opening, Lots(500));
    assert_eq!(m.total().unwrap(), usdt(2_575));
}

#[test]
fn margin_reduce_only_holds_the_fee_only() {
    let m = order_margin(
        units(),
        &long(BTC, px(500_000)),
        &request(Side::Sell, px(500_000), BTC, 10, true),
    )
    .unwrap();
    assert_eq!((m.opening, m.initial), (Lots(0), Amount::ZERO));
    assert_eq!(m.total().unwrap(), usdt(50));
}

#[test]
fn margin_check_order_refuses_short_collateral_and_leverage_above_the_bracket() {
    let req = request(Side::Buy, px(500_000), BTC, 10, false);
    assert_eq!(
        check_order(&tiers(), units(), &Position::FLAT, &req, usdt(5_050))
            .unwrap()
            .total()
            .unwrap(),
        usdt(5_050)
    );
    assert_eq!(
        check_order(
            &tiers(),
            units(),
            &Position::FLAT,
            &req,
            Amount::from_minor(5_050 * USDT - 1)
        ),
        Err(RiskError::InsufficientMargin)
    );
    // RSK-7: the position it would leave falls in a bracket whose max is below the leverage
    let brackets = three_brackets();
    let big = request(Side::Buy, px(500_000), 2 * BTC, 20, false); // 100 000 notional, ≤ 10×
    assert_eq!(
        check_order(&brackets, units(), &Position::FLAT, &big, usdt(1_000_000)),
        Err(RiskError::LeverageTooHigh)
    );
}

#[test]
fn margin_maintenance_at_mark() {
    // 50 000 × 0.5 % = 250
    assert_eq!(tiers().maintenance_margin(usdt(50_000)).unwrap(), usdt(250));
    let r = iso(long(BTC, px(500_000)), 5_000, 10)
        .margin_ratio(&tiers(), units(), px(500_000))
        .unwrap();
    assert_eq!((r.maintenance, r.equity), (usdt(250), usdt(5_000)));
    assert_eq!(r.bps(), Some(500)); // 250 / 5 000 = 5 %
    assert!(!r.is_liquidatable());
}

#[test]
fn margin_liquidation_price_long_and_short() {
    // long: 45 000 / 0.995 = 45 226.13…, at 45 226.1 equity 226.1 ≤ MM 226.1305
    let l = iso(long(BTC, px(500_000)), 5_000, 10);
    assert_eq!(
        l.liquidation_price(&tiers(), units()).unwrap(),
        Some(px(452_261))
    );
    assert!(
        l.margin_ratio(&tiers(), units(), px(452_261))
            .unwrap()
            .is_liquidatable()
    );
    assert!(
        !l.margin_ratio(&tiers(), units(), px(452_262))
            .unwrap()
            .is_liquidatable()
    );
    // short: 55 000 / 1.005 = 54 726.36…, at 54 726.4 equity 273.6 ≤ MM 273.632
    let s = iso(short(BTC, px(500_000)), 5_000, 10);
    assert_eq!(
        s.liquidation_price(&tiers(), units()).unwrap(),
        Some(px(547_264))
    );
    assert!(
        s.margin_ratio(&tiers(), units(), px(547_264))
            .unwrap()
            .is_liquidatable()
    );
    assert!(
        !s.margin_ratio(&tiers(), units(), px(547_263))
            .unwrap()
            .is_liquidatable()
    );
}

#[test]
fn margin_bankruptcy_price_long_and_short() {
    assert_eq!(
        iso(long(BTC, px(500_000)), 5_000, 10)
            .bankruptcy_price(units())
            .unwrap(),
        Some(px(450_000))
    );
    assert_eq!(
        iso(short(BTC, px(500_000)), 5_000, 10)
            .bankruptcy_price(units())
            .unwrap(),
        Some(px(550_000))
    );
    // rounding against the member: long ⌈⌉, short ⌊⌋ (1 lot of 1 minor unit per tick)
    let u = ContractUnits::new(3).unwrap();
    let mut p = Position::FLAT;
    p.apply_fill(u, Side::Buy, Ticks(100), Lots(1)).unwrap(); // entry 300
    let long1 = Isolated {
        position: p,
        margin: Amount::from_minor(31),
        leverage: lev(10),
    };
    assert_eq!(long1.bankruptcy_price(u).unwrap(), Some(Ticks(90))); // ⌈269 / 3⌉
    let mut q = Position::FLAT;
    q.apply_fill(u, Side::Sell, Ticks(100), Lots(1)).unwrap();
    let short1 = Isolated {
        position: q,
        margin: Amount::from_minor(31),
        leverage: lev(10),
    };
    assert_eq!(short1.bankruptcy_price(u).unwrap(), Some(Ticks(110))); // ⌊331 / 3⌋
}

#[test]
fn margin_long_fully_collateralized_has_neither_price() {
    // RSK-13: a long with margin ≥ entry value has neither
    let l = iso(long(BTC, px(500_000)), 50_000, 1);
    assert_eq!(l.bankruptcy_price(units()).unwrap(), None);
    assert_eq!(l.liquidation_price(&tiers(), units()).unwrap(), None);
    assert_eq!(
        Isolated {
            position: Position::FLAT,
            margin: Amount::ZERO,
            leverage: lev(10)
        }
        .liquidation_price(&tiers(), units())
        .unwrap(),
        None
    );
}

#[test]
fn margin_removable_keeps_the_loss_and_the_initial_margin() {
    // margin 6 000, mark 49 000: 6 000 − 1 000 − 4 900 = 100
    let l = iso(long(BTC, px(500_000)), 6_000, 10);
    assert_eq!(l.removable_margin(units(), px(490_000)).unwrap(), usdt(100));
    // mark 51 000: 6 000 + 0 − 5 100 = 900 (the profit is not released)
    assert_eq!(l.removable_margin(units(), px(510_000)).unwrap(), usdt(900));
    let mut m = l;
    assert_eq!(
        m.remove_margin(units(), px(490_000), Amount::from_minor(100 * USDT + 1)),
        Err(RiskError::InsufficientMargin)
    );
    m.remove_margin(units(), px(490_000), usdt(100)).unwrap();
    assert_eq!(m.margin, usdt(5_900));
    // what stays covers the initial margin: the ratio is below 1
    assert!(
        !m.margin_ratio(&tiers(), units(), px(490_000))
            .unwrap()
            .is_liquidatable()
    );
}

#[test]
fn margin_lowering_leverage_tops_up_raising_keeps() {
    // 10× → 5×: ⌈50 000 / 5⌉ − 5 000 = 5 000 from free collateral
    let mut l = iso(long(BTC, px(500_000)), 5_000, 10);
    assert_eq!(
        l.clone().set_leverage(
            &tiers(),
            units(),
            px(500_000),
            lev(5),
            Amount::from_minor(5_000 * USDT - 1)
        ),
        Err(RiskError::InsufficientMargin)
    );
    let c = l
        .set_leverage(&tiers(), units(), px(500_000), lev(5), usdt(9_950))
        .unwrap();
    assert_eq!((c.leverage, c.margin_added), (lev(5), usdt(5_000)));
    assert_eq!(l.margin, usdt(10_000));

    // 10× → 20× keeps 5 000; then remove at 50 000: 5 000 − 2 500 = 2 500
    let mut h = iso(long(BTC, px(500_000)), 5_000, 10);
    let c = h
        .set_leverage(&tiers(), units(), px(500_000), lev(20), Amount::ZERO)
        .unwrap();
    assert_eq!(c.margin_added, Amount::ZERO);
    assert_eq!(h.margin, usdt(5_000));
    assert_eq!(
        h.removable_margin(units(), px(500_000)).unwrap(),
        usdt(2_500)
    );
}

#[test]
fn margin_set_leverage_refusals() {
    let mut l = iso(long(BTC, px(500_000)), 5_000, 10);
    assert_eq!(
        l.set_leverage(&tiers(), units(), px(500_000), lev(21), usdt(1_000_000)),
        Err(RiskError::LeverageTooHigh)
    );
    // liquidatable at mark 45 000 → refused (RSK-10)
    assert_eq!(
        l.set_leverage(&tiers(), units(), px(450_000), lev(5), usdt(1_000_000)),
        Err(RiskError::InsufficientMargin)
    );
    assert_eq!(
        l,
        iso(long(BTC, px(500_000)), 5_000, 10),
        "unchanged after an error"
    );
    assert!(Leverage::new(0).is_err());
    // flat: records the leverage only
    let mut f = Isolated {
        position: Position::FLAT,
        margin: Amount::ZERO,
        leverage: lev(10),
    };
    f.set_leverage(&tiers(), units(), px(500_000), lev(3), Amount::ZERO)
        .unwrap();
    assert_eq!((f.leverage, f.margin), (lev(3), Amount::ZERO));
}

#[test]
fn margin_add_margin_rules() {
    let mut l = iso(long(BTC, px(500_000)), 5_000, 10);
    assert_eq!(
        l.add_margin(Amount::ZERO, usdt(10)),
        Err(RiskError::ZeroAmount)
    );
    assert_eq!(
        l.add_margin(usdt(11), usdt(10)),
        Err(RiskError::InsufficientMargin)
    );
    l.add_margin(usdt(10), usdt(10)).unwrap();
    assert_eq!(l.margin, usdt(5_010));
    let mut f = Isolated {
        position: Position::FLAT,
        margin: Amount::ZERO,
        leverage: lev(10),
    };
    assert_eq!(f.add_margin(usdt(1), usdt(10)), Err(RiskError::NoPosition));
}

#[test]
fn margin_free_collateral() {
    // 20 000 − 5 050 − 5 000 = 9 950, never below zero
    assert_eq!(
        free_collateral(usdt(20_000), usdt(5_050), usdt(5_000)).unwrap(),
        usdt(9_950)
    );
    assert_eq!(
        free_collateral(usdt(1), usdt(5), usdt(5)).unwrap(),
        Amount::ZERO
    );
}

fn three_brackets() -> MarginTiers {
    MarginTiers::new(vec![
        Bracket {
            notional_cap: Some(usdt(50_000)),
            max_leverage: lev(20),
            mmr_bps: 50,
        },
        Bracket {
            notional_cap: Some(usdt(250_000)),
            max_leverage: lev(10),
            mmr_bps: 100,
        },
        Bracket {
            notional_cap: None,
            max_leverage: lev(5),
            mmr_bps: 250,
        },
    ])
    .unwrap()
}

#[test]
fn margin_brackets_offsets_keep_maintenance_continuous() {
    let t = three_brackets();
    // MM at 100 000 = 1 000 − 250 = 750
    assert_eq!(t.maintenance_margin(usdt(100_000)).unwrap(), usdt(750));
    // 250 on both sides of 50 000
    assert_eq!(t.maintenance_margin(usdt(50_000)).unwrap(), usdt(250));
    assert_eq!(
        t.maintenance_margin(Amount::from_minor(50_000 * USDT + 1))
            .unwrap(),
        Amount::from_minor(250 * USDT + 1) // ⌈(x × 100 − offset) / 10 000⌉
    );
    // offset of the third bracket 4 000: at 250 000 both sides give 2 250
    assert_eq!(t.maintenance_margin(usdt(250_000)).unwrap(), usdt(2_250));
    assert_eq!(
        t.maintenance_margin(usdt(250_000).checked_add(Amount::from_minor(1)).unwrap())
            .unwrap(),
        Amount::from_minor(2_250 * USDT + 1)
    );
    assert_eq!(t.check_leverage(lev(10), usdt(100_000)), Ok(()));
    assert_eq!(
        t.check_leverage(lev(11), usdt(100_000)),
        Err(RiskError::LeverageTooHigh)
    );
    assert_eq!(t.max_leverage(), lev(20));
}

#[test]
fn margin_brackets_invalid_tables() {
    let b = |cap: Option<i128>, l: u32, mmr: u32| Bracket {
        notional_cap: cap.map(usdt),
        max_leverage: lev(l),
        mmr_bps: mmr,
    };
    for table in [
        vec![],
        vec![b(Some(10), 20, 50)],                   // last bounded
        vec![b(None, 20, 50), b(None, 10, 100)],     // unbounded not last
        vec![b(Some(10), 10, 50), b(None, 20, 100)], // leverage increases
        vec![b(Some(10), 20, 100), b(None, 10, 50)], // MMR decreases
        vec![b(Some(10), 20, 50), b(Some(5), 10, 100), b(None, 5, 100)], // caps not ascending
        vec![b(None, 20, 500)],                      // MMR × leverage ≥ 100 %
    ] {
        assert_eq!(
            MarginTiers::new(table.clone()),
            Err(RiskError::InvalidTiers),
            "{table:?}"
        );
    }
}

#[test]
fn margin_fee_rounds_up() {
    assert_eq!(
        fee_on(Amount::from_minor(1), 1).unwrap(),
        Amount::from_minor(1)
    );
    assert_eq!(
        fee_on(Amount::from_minor(10_000), 5).unwrap(),
        Amount::from_minor(5)
    );
    assert_eq!(
        fee_on(Amount::from_minor(10_001), 5).unwrap(),
        Amount::from_minor(6)
    );
}

// ---------------------------------------------------------------------------------------------
// Liquidation settlement (RSK-21, RSK-22, RSK-25, RSK-26)
// ---------------------------------------------------------------------------------------------

/// Liquidation fee 50 bps; trading fee 5 bps of the fill.
fn liq(
    isolated: &Isolated,
    price: Ticks,
    lots: u64,
    fund: i128,
) -> oxb_engine_risk::FillSettlement {
    let notional = units().value(price, Lots(lots)).unwrap();
    settle_liquidation_fill(
        isolated,
        units(),
        LiquidationFill {
            price,
            size: Lots(lots),
            trading_fee: fee_on(notional, 5).unwrap(),
        },
        50,
        Amount::from_minor(fund),
    )
    .unwrap()
}

fn assert_balanced(s: &oxb_engine_risk::FillSettlement, before: &Isolated) {
    let sum: i128 = [
        LiqAccount::PositionMargin,
        LiqAccount::Counterparty,
        LiqAccount::Fees,
        LiqAccount::Insurance,
    ]
    .iter()
    .map(|a| s.net(*a).minor())
    .sum();
    assert_eq!(sum, 0, "postings balance (LED-3): {:?}", s.postings);
    assert!(
        s.postings
            .iter()
            .all(|p| p.amount.minor() > 0 && p.from != p.to)
    );
    assert_eq!(s.net(LiqAccount::Insurance), s.insurance_delta);
    assert_eq!(
        s.net(LiqAccount::Counterparty).minor(),
        -s.realized_pnl.minor()
    );
    assert_eq!(
        s.after.margin.minor(),
        before.margin.minor() + s.net(LiqAccount::PositionMargin).minor()
    );
    assert!(s.after.margin.minor() >= 0);
}

fn flows(s: &oxb_engine_risk::FillSettlement) -> Vec<(LiqFlow, i128)> {
    s.postings
        .iter()
        .map(|p| (p.flow, p.amount.minor()))
        .collect()
}

#[test]
fn liquidation_full_fill_above_bankruptcy_pays_fee_and_remainder_to_the_fund() {
    // long 1 BTC at 50 000, margin 5 000, closed in full at 46 000:
    // loss 4 000 from margin, fee 23, liquidation fee 230, remainder 1 000 − 23 − 230 = 747
    let before = iso(long(BTC, px(500_000)), 5_000, 10);
    let s = liq(&before, px(460_000), BTC, 0);
    assert_balanced(&s, &before);
    assert_eq!(
        flows(&s),
        vec![
            (LiqFlow::Loss, 4_000 * USDT),
            (LiqFlow::TradingFee, 23 * USDT),
            (LiqFlow::LiquidationFee, 230 * USDT),
            (LiqFlow::Remainder, 747 * USDT),
        ]
    );
    assert_eq!(s.insurance_delta, usdt(977));
    assert!(s.after.position.is_flat());
    assert_eq!((s.after.margin, s.shortfall), (Amount::ZERO, Amount::ZERO));
}

#[test]
fn liquidation_partial_keeps_the_rest_and_lowers_the_ratio() {
    // half at 46 000: loss 2 000, fee 11.5, no liquidation fee, margin 2 988.5 stays
    let before = iso(long(BTC, px(500_000)), 5_000, 10);
    let s = liq(&before, px(460_000), 500, 0);
    assert_balanced(&s, &before);
    assert_eq!(
        flows(&s),
        vec![
            (LiqFlow::Loss, 2_000 * USDT),
            (LiqFlow::TradingFee, 11_500_000)
        ]
    );
    assert_eq!(s.insurance_delta, Amount::ZERO);
    assert_eq!(s.after.position.size(), Lots(500));
    assert_eq!(s.after.margin, Amount::from_minor(2_988_500_000));
    let r0 = before.margin_ratio(&tiers(), units(), px(460_000)).unwrap();
    let r1 = s
        .after
        .margin_ratio(&tiers(), units(), px(460_000))
        .unwrap();
    assert!(
        r1.bps().unwrap() < r0.bps().unwrap(),
        "RSK-25: {r0:?} → {r1:?}"
    );
}

#[test]
fn liquidation_at_bankruptcy_the_fund_covers_the_trading_fee() {
    // at 45 000 the loss takes the whole margin: the fund pays the 22.5 fee
    let before = iso(long(BTC, px(500_000)), 5_000, 10);
    let s = liq(&before, px(450_000), BTC, 1_000 * USDT);
    assert_balanced(&s, &before);
    assert_eq!(
        flows(&s),
        vec![
            (LiqFlow::Loss, 5_000 * USDT),
            (LiqFlow::FeeCover, 22_500_000)
        ]
    );
    assert_eq!(s.insurance_delta, Amount::from_minor(-22_500_000));
    assert!(!s.is_shortfall());
}

#[test]
fn liquidation_worse_than_bankruptcy_with_an_empty_fund_is_a_shortfall() {
    // at 44 000: loss 6 000 — margin 5 000, fund covers 1 000 + fee 22; fund held 500
    let before = iso(long(BTC, px(500_000)), 5_000, 10);
    let s = liq(&before, px(440_000), BTC, 500 * USDT);
    assert_balanced(&s, &before);
    assert_eq!(
        flows(&s),
        vec![
            (LiqFlow::Loss, 5_000 * USDT),
            (LiqFlow::LossCover, 1_000 * USDT),
            (LiqFlow::FeeCover, 22 * USDT),
        ]
    );
    assert_eq!(s.insurance_delta, usdt(-1_022));
    assert!(s.is_shortfall());
    assert_eq!(s.shortfall, usdt(522), "RSK-26: the fund ends at −522");
}

#[test]
fn liquidation_short_and_profitable_fills() {
    // short 1 BTC at 50 000 closed at 49 000 (a profit): counterparty → margin 1 000
    let before = iso(short(BTC, px(500_000)), 5_000, 10);
    let s = liq(&before, px(490_000), BTC, 0);
    assert_balanced(&s, &before);
    assert_eq!(s.realized_pnl, usdt(1_000));
    assert_eq!(flows(&s)[0], (LiqFlow::Profit, 1_000 * USDT));
    // fee 24.5, liquidation fee 245, rest 6 000 − 24.5 − 245 = 5 730.5
    assert_eq!(s.insurance_delta, Amount::from_minor(5_975_500_000));
}

#[test]
fn liquidation_fee_capped_at_what_is_left() {
    // long at 50 000, margin 5 000, closed at 45 100: 100 left − fee 22.55 → 77.45 < 225.5
    let before = iso(long(BTC, px(500_000)), 5_000, 10);
    let s = liq(&before, px(451_000), BTC, 0);
    assert_balanced(&s, &before);
    let f = flows(&s);
    assert_eq!(f.last(), Some(&(LiqFlow::LiquidationFee, 77_450_000)));
    assert!(!f.iter().any(|(flow, _)| *flow == LiqFlow::Remainder));
}

#[test]
fn liquidation_settlement_refusals() {
    let before = iso(long(BTC, px(500_000)), 5_000, 10);
    let fill = |lots| LiquidationFill {
        price: px(460_000),
        size: Lots(lots),
        trading_fee: Amount::ZERO,
    };
    assert_eq!(
        settle_liquidation_fill(&before, units(), fill(BTC + 1), 50, Amount::ZERO),
        Err(RiskError::NotClosing)
    );
    let flat = Isolated {
        position: Position::FLAT,
        margin: Amount::ZERO,
        leverage: lev(10),
    };
    assert_eq!(
        settle_liquidation_fill(&flat, units(), fill(1), 50, Amount::ZERO),
        Err(RiskError::NoPosition)
    );
}

// ---------------------------------------------------------------------------------------------
// Liquidation stages (RSK-20, RSK-23, RSK-24)
// ---------------------------------------------------------------------------------------------

fn mark(price: Ticks, seq: u64) -> PriceTick {
    PriceTick {
        source: WorkingType::Mark,
        price,
        seq,
    }
}

fn close_kind(l: &oxb_engine_risk::Liquidation) -> (Side, OrderKind) {
    match l.close {
        Command::Place(o) => (o.side, o.kind),
        ref other => panic!("not a place: {other:?}"),
    }
}

#[test]
fn liquidation_stages_partial_full_then_market() {
    let mut liq = Liquidator::new(LiquidationConfig::default());
    let mut triggers = TriggerBook::new();
    let m = MemberId(7);
    let mut positions = BTreeMap::from([(m, iso(long(BTC, px(500_000)), 5_000, 10))]);
    // 45 300 is past the liquidation price 45 226.1? no: above it → not liquidatable
    assert!(
        liq.on_mark(
            mark(px(453_000), 1),
            &tiers(),
            units(),
            &positions,
            &mut triggers
        )
        .unwrap()
        .is_empty()
    );

    // 45 200: partial ⌈1 000 × 50 %⌉ = 500 lots, IOC sell at the bankruptcy price 45 000
    let out = liq
        .on_mark(
            mark(px(452_000), 2),
            &tiers(),
            units(),
            &positions,
            &mut triggers,
        )
        .unwrap();
    assert_eq!(out.len(), 1);
    let l = &out[0];
    assert_eq!((l.member, l.stage), (m, LiquidationStage::Partial));
    assert_eq!(l.order_id, OrderId(LIQUIDATION_ORDER_BIT));
    assert_eq!(l.bankruptcy_price, Some(px(450_000)));
    assert_eq!(l.cancel, Command::CancelAll { member: m });
    assert_eq!(
        close_kind(l),
        (
            Side::Sell,
            OrderKind::Limit {
                price: px(450_000),
                size: Lots(500),
                tif: TimeInForce::Ioc
            }
        )
    );
    assert_eq!(
        l.close_msg_id("BTCUSDTPERP"),
        format!("liq:BTCUSDTPERP:2:{}", LIQUIDATION_ORDER_BIT)
    );
    assert_eq!(
        l.cancel_msg_id("BTCUSDTPERP"),
        format!("liq:BTCUSDTPERP:2:{}:cancel", LIQUIDATION_ORDER_BIT)
    );

    // in flight: the next tick waits
    assert!(
        liq.on_mark(
            mark(px(451_000), 3),
            &tiers(),
            units(),
            &positions,
            &mut triggers
        )
        .unwrap()
        .is_empty()
    );
    assert!(!liq.on_order_ended(OrderId(1)));
    assert!(liq.on_order_ended(l.order_id));

    // the partial did not fill: a full close of the whole size, IOC at bankruptcy
    let out = liq
        .on_mark(
            mark(px(451_000), 4),
            &tiers(),
            units(),
            &positions,
            &mut triggers,
        )
        .unwrap();
    assert_eq!(out[0].stage, LiquidationStage::Full);
    assert_eq!(out[0].order_id, OrderId(LIQUIDATION_ORDER_BIT | 1));
    assert_eq!(
        close_kind(&out[0]),
        (
            Side::Sell,
            OrderKind::Limit {
                price: px(450_000),
                size: Lots(BTC),
                tif: TimeInForce::Ioc
            }
        )
    );
    liq.on_order_ended(out[0].order_id);

    // after a full stage: market closes
    let out = liq
        .on_mark(
            mark(px(451_000), 5),
            &tiers(),
            units(),
            &positions,
            &mut triggers,
        )
        .unwrap();
    assert_eq!(out[0].stage, LiquidationStage::FullMarket);
    assert_eq!(
        close_kind(&out[0]),
        (
            Side::Sell,
            OrderKind::Market {
                amount: MarketAmount::Base(Lots(BTC))
            }
        )
    );
    liq.on_order_ended(out[0].order_id);

    // flat: the episode ends; a new one starts partial again
    positions.insert(
        m,
        Isolated {
            position: Position::FLAT,
            margin: Amount::ZERO,
            leverage: lev(10),
        },
    );
    assert!(
        liq.on_mark(
            mark(px(451_000), 6),
            &tiers(),
            units(),
            &positions,
            &mut triggers
        )
        .unwrap()
        .is_empty()
    );
    assert_eq!(liq.episodes().count(), 0);
    positions.insert(m, iso(long(BTC, px(500_000)), 5_000, 10));
    let out = liq
        .on_mark(
            mark(px(451_000), 7),
            &tiers(),
            units(),
            &positions,
            &mut triggers,
        )
        .unwrap();
    assert_eq!(out[0].stage, LiquidationStage::Partial);
}

/// RSK-28: a stage whose commands were never appended is undone, so the member is not left
/// waiting on an order matching never saw; the next tick decides the same stage again.
#[test]
fn a_stage_never_appended_is_reverted_and_decided_again() {
    let mut liq = Liquidator::new(LiquidationConfig::default());
    let mut triggers = TriggerBook::new();
    let m = MemberId(7);
    let positions = BTreeMap::from([(m, iso(long(BTC, px(500_000)), 5_000, 10))]);
    let run = |liq: &mut Liquidator, seq: u64, triggers: &mut TriggerBook| {
        liq.on_mark(
            mark(px(452_000), seq),
            &tiers(),
            units(),
            &positions,
            triggers,
        )
        .unwrap()
    };
    let before = liq
        .episodes()
        .find(|(member, _)| *member == m)
        .map(|(_, e)| e);
    let first = run(&mut liq, 1, &mut triggers);
    assert_eq!(first[0].stage, LiquidationStage::Partial);
    // in flight, the member waits
    assert!(run(&mut liq, 2, &mut triggers).is_empty());
    // another id or member changes nothing
    assert!(!liq.revert(m, OrderId(1), before));
    assert!(!liq.revert(MemberId(8), first[0].order_id, before));
    assert!(liq.revert(m, first[0].order_id, before));
    assert_eq!(liq.episodes().count(), 0);
    let again = run(&mut liq, 3, &mut triggers);
    assert_eq!(again[0].stage, LiquidationStage::Partial);
    assert_ne!(again[0].order_id, first[0].order_id);

    // a later stage goes back to the stage before it, not to a new episode
    assert!(liq.on_order_ended(again[0].order_id));
    let partial = liq
        .episodes()
        .find(|(member, _)| *member == m)
        .map(|(_, e)| e);
    let full = run(&mut liq, 4, &mut triggers);
    assert_eq!(full[0].stage, LiquidationStage::Full);
    assert!(liq.revert(m, full[0].order_id, partial));
    assert_eq!(
        run(&mut liq, 5, &mut triggers)[0].stage,
        LiquidationStage::Full
    );
}

#[test]
fn liquidation_episode_ends_when_the_ratio_recovers() {
    let mut liq = Liquidator::new(LiquidationConfig::default());
    let mut triggers = TriggerBook::new();
    let m = MemberId(1);
    let positions = BTreeMap::from([(m, iso(long(BTC, px(500_000)), 5_000, 10))]);
    let out = liq
        .on_mark(
            mark(px(452_000), 1),
            &tiers(),
            units(),
            &positions,
            &mut triggers,
        )
        .unwrap();
    liq.on_order_ended(out[0].order_id);
    assert!(
        liq.on_mark(
            mark(px(480_000), 2),
            &tiers(),
            units(),
            &positions,
            &mut triggers
        )
        .unwrap()
        .is_empty()
    );
    assert_eq!(liq.episodes().count(), 0);
    let out = liq
        .on_mark(
            mark(px(452_000), 3),
            &tiers(),
            units(),
            &positions,
            &mut triggers,
        )
        .unwrap();
    assert_eq!(out[0].stage, LiquidationStage::Partial, "a new episode");
}

#[test]
fn liquidation_partial_skipped_when_it_is_the_whole_size_or_off() {
    let positions = BTreeMap::from([(MemberId(1), iso(long(1, px(500_000)), 5, 10))]);
    let mut triggers = TriggerBook::new();
    // ⌈1 × 50 %⌉ = 1 = the whole size
    let mut liq = Liquidator::new(LiquidationConfig::default());
    let out = liq
        .on_mark(
            mark(px(452_000), 1),
            &tiers(),
            units(),
            &positions,
            &mut triggers,
        )
        .unwrap();
    assert_eq!(out[0].stage, LiquidationStage::Full);
    for partial_bps in [0, 10_000, 12_000] {
        let positions = BTreeMap::from([(MemberId(1), iso(long(BTC, px(500_000)), 5_000, 10))]);
        let mut liq = Liquidator::new(LiquidationConfig {
            partial_bps,
            ..LiquidationConfig::default()
        });
        let out = liq
            .on_mark(
                mark(px(452_000), 1),
                &tiers(),
                units(),
                &positions,
                &mut triggers,
            )
            .unwrap();
        assert_eq!(
            out[0].stage,
            LiquidationStage::Full,
            "partial_bps {partial_bps}"
        );
    }
}

#[test]
fn liquidation_order_within_a_tick_ratio_descending_then_member() {
    // at mark 45 000: equity ≤ 0 first, then the largest ratio, ties by member id
    let p = |margin: i128| iso(long(BTC, px(500_000)), margin, 10);
    let positions = BTreeMap::from([
        (MemberId(1), p(5_100)), // equity 100, MM 225 → 22 500 bps
        (MemberId(2), p(5_000)), // equity 0 → first
        (MemberId(3), p(5_200)), // equity 200 → 11 250 bps
        (MemberId(4), p(5_100)), // tie with member 1
        (MemberId(5), p(9_000)), // safe
    ]);
    let mut liq = Liquidator::new(LiquidationConfig::default());
    let out = liq
        .on_mark(
            mark(px(450_000), 1),
            &tiers(),
            units(),
            &positions,
            &mut TriggerBook::new(),
        )
        .unwrap();
    let order: Vec<u128> = out.iter().map(|l| l.member.0).collect();
    assert_eq!(order, vec![2, 1, 4, 3]);
    assert_eq!(out[0].ratio_bps, None);
    // order ids follow that order
    let ids: Vec<u64> = out
        .iter()
        .map(|l| l.order_id.0 & !LIQUIDATION_ORDER_BIT)
        .collect();
    assert_eq!(ids, vec![0, 1, 2, 3]);
}

#[test]
fn liquidation_runs_on_mark_ticks_only() {
    let positions = BTreeMap::from([(MemberId(1), iso(long(BTC, px(500_000)), 5_000, 10))]);
    let mut liq = Liquidator::new(LiquidationConfig::default());
    let last = PriceTick {
        source: WorkingType::Contract,
        price: px(400_000),
        seq: 1,
    };
    assert_eq!(
        liq.on_mark(last, &tiers(), units(), &positions, &mut TriggerBook::new()),
        Err(RiskError::NotMarkTick)
    );
    assert_eq!(liq.next_seq(), 0);
}

#[test]
fn liquidation_short_closes_with_a_buy_at_its_bankruptcy_price() {
    let positions = BTreeMap::from([(MemberId(9), iso(short(BTC, px(500_000)), 5_000, 10))]);
    let mut liq = Liquidator::new(LiquidationConfig {
        partial_bps: 0,
        ..LiquidationConfig::default()
    });
    let out = liq
        .on_mark(
            mark(px(548_000), 1),
            &tiers(),
            units(),
            &positions,
            &mut TriggerBook::new(),
        )
        .unwrap();
    assert_eq!(
        close_kind(&out[0]),
        (
            Side::Buy,
            OrderKind::Limit {
                price: px(550_000),
                size: Lots(BTC),
                tif: TimeInForce::Ioc
            }
        )
    );
}

// ---------------------------------------------------------------------------------------------
// Reduce-only excess (FUT-4, FUT-10)
// ---------------------------------------------------------------------------------------------

#[test]
fn reduce_only_excess_keeps_oldest_first_while_they_fit() {
    let m = MemberId(1);
    let ro = |id: u64, side, lots: u64, seq: u64| RestingOrder {
        id: OrderId(id),
        member: m,
        side,
        price: Ticks(1),
        remaining: Lots(lots),
        seq: Seq(seq),
    };
    let resting = [
        ro(14, Side::Buy, 2, 4),  // opening side of a long → cancelled
        ro(11, Side::Sell, 4, 1), // fits (4 of 10)
        ro(12, Side::Sell, 5, 2), // fits (9 of 10)
        ro(13, Side::Sell, 3, 3), // past the size → cancelled
    ];
    let cancelled: Vec<u64> = reduce_only_excess(&long(10, px(1)), m, &resting)
        .into_iter()
        .map(|c| match c {
            Command::Cancel { id, member } => {
                assert_eq!(member, m);
                id.0
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(cancelled, vec![13, 14]);
    // flat: every resting reduce-only order goes
    assert_eq!(reduce_only_excess(&Position::FLAT, m, &resting).len(), 4);
    // another member's orders are not touched
    assert!(reduce_only_excess(&long(10, px(1)), MemberId(2), &resting).is_empty());
}

// ---------------------------------------------------------------------------------------------
// Funding (RSK-30, RSK-31, RSK-33)
// ---------------------------------------------------------------------------------------------

mod funding {
    use super::*;
    use oxb_engine_risk::{
        FUNDING_INTERVAL_MS, FundingConfig, FundingError, FundingRate, PremiumSampler,
        funding_payments, funding_residual, premium,
    };

    #[test]
    fn rate_interest_clamp_and_cap() {
        // rate = clamp(P + clamp(0.01 % − P, ± 0.05 %), ± 0.75 %), in 10⁻⁸ parts
        let c = FundingConfig::default();
        for (p, want) in [
            (0, 10_000),      // interest alone
            (30_000, 10_000), // inside the clamp → the interest rate
            (-30_000, 10_000),
            (100_000, 50_000),    // 0.1 % − 0.05 %
            (-100_000, -50_000),  // −0.1 % + 0.05 %
            (2_000_000, 750_000), // capped
            (-2_000_000, -750_000),
            (800_000, 750_000), // 0.8 % − 0.05 % = 0.75 %
            (-700_000, -650_000),
        ] {
            assert_eq!(c.rate(FundingRate(p)), FundingRate(want), "premium {p}");
        }
    }

    #[test]
    fn premium_of_one_sample_truncates_toward_zero() {
        assert_eq!(
            premium(Ticks(500_500), Ticks(500_000)).unwrap(),
            FundingRate(100_000)
        );
        assert_eq!(
            premium(Ticks(2), Ticks(3)).unwrap(),
            FundingRate(-33_333_333)
        );
        assert_eq!(
            premium(Ticks(4), Ticks(3)).unwrap(),
            FundingRate(33_333_333)
        );
        assert_eq!(premium(Ticks(1), Ticks(0)), Err(RiskError::ZeroPrice));
    }

    #[test]
    fn sampler_takes_one_sample_per_minute_inside_the_interval() {
        let next = 3 * FUNDING_INTERVAL_MS;
        let start = next - FUNDING_INTERVAL_MS;
        let mut s = PremiumSampler::new(FundingConfig::default(), next).unwrap();
        // outside the interval or between minutes: ignored
        assert!(!s.sample(start - 60_000, Ticks(101), Ticks(100)).unwrap());
        assert!(!s.sample(start + 250, Ticks(101), Ticks(100)).unwrap());
        assert!(s.sample(start, Ticks(101), Ticks(100)).unwrap()); // +1 %
        assert!(s.sample(start + 60_000, Ticks(100), Ticks(100)).unwrap()); // 0
        assert!(s.sample(start + 120_000, Ticks(98), Ticks(100)).unwrap()); // −2 %
        assert_eq!(
            s.sample(start + 60_000, Ticks(100), Ticks(100)),
            Err(FundingError::OutOfOrder {
                at_ms: start + 60_000,
                last_ms: start + 120_000
            })
        );
        // average (1 % + 0 − 2 %) / 3 = −0.333… % truncated toward zero
        assert_eq!(s.average(), Some(FundingRate(-333_333)));
        assert_eq!(s.estimate(), Some(FundingRate(-333_333 + 50_000)));
        assert!(matches!(
            s.close(next - 60_000),
            Err(FundingError::WrongFundingTime { .. })
        ));
        let r = s.close(next).unwrap();
        assert_eq!((r.funding_ms, r.samples), (next, 3));
        assert_eq!(r.rate, Some(FundingRate(-283_333)));
        // the closing tick is the next interval's first sample
        assert_eq!(s.next_funding_ms(), next + FUNDING_INTERVAL_MS);
        assert!(s.sample(next, Ticks(100), Ticks(100)).unwrap());
    }

    #[test]
    fn sampler_without_samples_closes_with_no_rate() {
        let mut s = PremiumSampler::new(FundingConfig::default(), FUNDING_INTERVAL_MS).unwrap();
        let r = s.close(FUNDING_INTERVAL_MS).unwrap();
        assert_eq!((r.samples, r.premium, r.rate), (0, None, None));
        assert!(PremiumSampler::new(FundingConfig::default(), FUNDING_INTERVAL_MS + 1).is_err());
        assert_eq!(
            FundingConfig::default().next_funding_after(1),
            FUNDING_INTERVAL_MS
        );
        assert_eq!(
            FundingConfig::default().next_funding_after(FUNDING_INTERVAL_MS),
            2 * FUNDING_INTERVAL_MS
        );
        assert!(FundingConfig::new(1_000, 0, 0, 0, 0).is_err());
        assert!(FundingConfig::new(1_000, 300, 0, 0, 0).is_err());
    }

    fn pos(m: u128, p: Position, margin: i128) -> (MemberId, Isolated) {
        (
            MemberId(m),
            Isolated {
                position: p,
                margin: Amount::from_minor(margin),
                leverage: lev(10),
            },
        )
    }

    #[test]
    fn payments_longs_pay_shorts_at_a_positive_rate() {
        // 1 BTC at mark 50 000 at 0.01 %: 5 USDT each way
        let ps = funding_payments(
            units(),
            px(500_000),
            FundingRate(10_000),
            [
                pos(1, long(BTC, px(500_000)), 5_000 * USDT),
                pos(2, short(BTC, px(500_000)), 5_000 * USDT),
                pos(3, Position::FLAT, 0),
            ],
        )
        .unwrap();
        let got: Vec<(u128, Direction, i128, i128)> = ps
            .iter()
            .map(|p| (p.member.0, p.direction, p.due.minor(), p.amount.minor()))
            .collect();
        assert_eq!(
            got,
            vec![
                (1, Direction::Long, 5 * USDT, -5 * USDT),
                (2, Direction::Short, 5 * USDT, 5 * USDT)
            ]
        );
        assert_eq!(ps[0].notional, usdt(50_000));
        assert_eq!(funding_residual(&ps).unwrap(), Amount::ZERO);
    }

    #[test]
    fn payments_shorts_pay_at_a_negative_rate_and_rounding_goes_to_the_fund() {
        // notional 99 999 minor at 10⁻⁸ × 3: payer ⌈2.99997⌉ … use a rate giving a fraction
        let u = ContractUnits::new(1).unwrap();
        let mut l = Position::FLAT;
        l.apply_fill(u, Side::Buy, Ticks(33_333), Lots(3)).unwrap();
        let mut s = Position::FLAT;
        s.apply_fill(u, Side::Sell, Ticks(33_333), Lots(3)).unwrap();
        // notional 99 999 × 0.5 % = 499.995: the short pays ⌈⌉ 500, the long gets ⌊⌋ 499
        let ps = funding_payments(
            u,
            Ticks(33_333),
            FundingRate(-500_000),
            [pos(1, l, 10_000), pos(2, s, 10_000)],
        )
        .unwrap();
        let got: Vec<(u128, i128)> = ps.iter().map(|p| (p.member.0, p.amount.minor())).collect();
        assert_eq!(got, vec![(1, 499), (2, -500)]);
        assert_eq!(
            funding_residual(&ps).unwrap(),
            Amount::from_minor(1),
            "the fund keeps the payer's rounding"
        );
    }

    #[test]
    fn payments_payer_capped_at_its_margin_the_fund_covers() {
        let ps = funding_payments(
            units(),
            px(500_000),
            FundingRate(10_000),
            [
                pos(1, long(BTC, px(500_000)), 3 * USDT),
                pos(2, short(BTC, px(500_000)), 0),
            ],
        )
        .unwrap();
        let got: Vec<(i128, i128)> = ps
            .iter()
            .map(|p| (p.due.minor(), p.amount.minor()))
            .collect();
        assert_eq!(got, vec![(5 * USDT, -3 * USDT), (5 * USDT, 5 * USDT)]);
        assert_eq!(
            funding_residual(&ps).unwrap(),
            usdt(-2),
            "the fund covers the payer's shortfall"
        );
        // zero rate: no payment; zero mark refused
        assert!(
            funding_payments(
                units(),
                px(1),
                FundingRate::ZERO,
                [pos(1, long(1, px(1)), 1)]
            )
            .unwrap()
            .is_empty()
        );
        assert_eq!(
            funding_payments(
                units(),
                Ticks(0),
                FundingRate(1),
                [pos(1, long(1, px(1)), 1)]
            ),
            Err(RiskError::ZeroPrice)
        );
    }

    #[test]
    fn apply_funding_moves_the_margin_never_below_zero() {
        let mut i = Isolated {
            position: long(BTC, px(500_000)),
            margin: usdt(5),
            leverage: lev(10),
        };
        i.apply_funding(usdt(-5)).unwrap();
        assert_eq!(i.margin, Amount::ZERO);
        assert_eq!(
            i.apply_funding(Amount::from_minor(-1)),
            Err(RiskError::InsufficientMargin)
        );
        i.apply_funding(usdt(2)).unwrap();
        assert_eq!(i.margin, usdt(2));
        let mut f = Isolated {
            position: Position::FLAT,
            margin: Amount::ZERO,
            leverage: lev(10),
        };
        assert_eq!(f.apply_funding(usdt(1)), Err(RiskError::NoPosition));
    }
}

// ---------------------------------------------------------------------------------------------
// Mark price (RSK-1, RSK-8)
// ---------------------------------------------------------------------------------------------

mod mark {
    use super::*;
    use oxb_engine_risk::{BasisSource, EMA_SCALE, MarkConfig, MarkInput, MarkPricer};

    fn input(index: u64, bid: Option<u64>, ask: Option<u64>, last: Option<u64>) -> MarkInput {
        MarkInput {
            index: Ticks(index),
            bid: bid.map(Ticks),
            ask: ask.map(Ticks),
            last: last.map(Ticks),
        }
    }

    #[test]
    fn first_sample_seeds_then_ema_moves_by_two_over_n_plus_one() {
        // window 60 s / 250 ms = 240 samples: each next step moves 2 / 241 of the difference
        let mut m = MarkPricer::new(MarkConfig::default());
        let a = m
            .step(250, input(100_000, Some(100_010), Some(100_030), None))
            .unwrap();
        assert_eq!(
            (a.mark, a.basis, a.source),
            (Ticks(100_020), 20, BasisSource::Mid)
        );
        assert_eq!(a.basis_ema, 20 * EMA_SCALE);
        // basis 20 → sample 261: EMA = 20 + ⌊(261 − 20) × 2 / 241⌋ = 22 ticks
        let b = m
            .step(500, input(100_000, None, None, Some(100_261)))
            .unwrap();
        assert_eq!(b.source, BasisSource::Last);
        assert_eq!(
            b.basis_ema,
            20 * EMA_SCALE + (241 * EMA_SCALE * 2).div_euclid(241)
        );
        assert_eq!(b.mark, Ticks(100_022));
        // no book price: EMA held
        let c = m.step(750, input(100_000, None, None, None)).unwrap();
        assert_eq!((c.basis_ema, c.source), (b.basis_ema, BasisSource::None));
        assert!(
            m.step(750, input(100_000, None, None, None)).is_err(),
            "out of order"
        );
    }

    #[test]
    fn basis_capped_to_the_band_and_truncated_toward_the_index() {
        // cap 50 bps of 100 000 = 500 ticks; a crossed book falls back to the last price
        let mut m = MarkPricer::new(MarkConfig::default());
        let a = m
            .step(250, input(100_000, Some(102_000), Some(102_100), None))
            .unwrap();
        assert_eq!((a.mark, a.basis), (Ticks(100_500), 500));
        let mut n = MarkPricer::new(MarkConfig::default());
        let b = n
            .step(
                250,
                input(100_000, Some(99_000), Some(98_000), Some(99_999)),
            )
            .unwrap();
        assert_eq!((b.source, b.mark), (BasisSource::Last, Ticks(99_999)));
        let mut o = MarkPricer::new(MarkConfig::default());
        let c = o.step(250, input(100_000, None, None, Some(1))).unwrap();
        assert_eq!(c.mark, Ticks(99_500));
    }
}

// ---------------------------------------------------------------------------------------------
// Stop, stop-limit and TP/SL through the risk service: the trigger phase left by OXB-8.13
// ---------------------------------------------------------------------------------------------

/// A conditional order of `member` on `side` held by the book.
fn cond(
    id: u64,
    member: u128,
    side: Side,
    trigger: TriggerKind,
    stop: u64,
    working_type: WorkingType,
    size: OrderSize,
) -> Conditional {
    Conditional {
        id: OrderId(id),
        member: MemberId(member),
        side,
        trigger,
        stop: px(stop),
        working_type,
        size,
        reduce_only: trigger.is_tp_sl(),
        execution: Execution::Market,
        parent: None,
        armed: true,
    }
}

fn tick(source: WorkingType, price: u64, seq: u64) -> PriceTick {
    PriceTick {
        source,
        price: px(price),
        seq,
    }
}

fn position_book(entries: &[(u128, Position)]) -> PositionBook {
    let mut book = PositionBook::new(units());
    for (m, p) in entries {
        book.restore(MemberId(*m), *p);
    }
    book
}

fn submitted(actions: &[TriggerAction]) -> Vec<(u64, Command)> {
    actions
        .iter()
        .filter_map(|a| match a {
            TriggerAction::Submit(t) => Some((t.order.id.0, t.command)),
            TriggerAction::Cancelled { .. } => None,
        })
        .collect()
}

fn market_buy_sell(side_lots: u64) -> OrderKind {
    OrderKind::Market {
        amount: MarketAmount::Base(Lots(side_lots)),
    }
}

fn place_kind(command: &Command) -> OrderKind {
    match command {
        Command::Place(o) => o.kind,
        other => panic!("not a place: {other:?}"),
    }
}

#[test]
fn stop_orders_fire_through_the_risk_service() {
    // FUT-6, FUT-7: a buy stop fires at or above, a sell stop at or below, on its own working
    // price only, in order id order; a STOP_LIMIT becomes a limit order.
    let mut book = TriggerBook::new();
    let none = position_book(&[]);
    book.insert(cond(
        3,
        1,
        Side::Buy,
        TriggerKind::Stop,
        510_000,
        WorkingType::Mark,
        OrderSize::Lots(Lots(2)),
    ))
    .unwrap();
    book.insert(Conditional {
        execution: Execution::Limit {
            price: px(511_000),
            tif: TimeInForce::Gtc,
        },
        ..cond(
            1,
            2,
            Side::Buy,
            TriggerKind::Stop,
            505_000,
            WorkingType::Mark,
            OrderSize::Lots(Lots(1)),
        )
    })
    .unwrap();
    book.insert(cond(
        2,
        3,
        Side::Sell,
        TriggerKind::Stop,
        490_000,
        WorkingType::Contract,
        OrderSize::Lots(Lots(4)),
    ))
    .unwrap();

    // below every stop of its own kind, and a last tick does not move a mark stop
    assert!(
        book.on_tick(tick(WorkingType::Mark, 504_999, 1), &none)
            .is_empty()
    );
    assert!(
        book.on_tick(tick(WorkingType::Contract, 600_000, 2), &none)
            .is_empty()
    );
    // exactly at the stop fires (≥), the other buy stop still waits
    let a = book.on_tick(tick(WorkingType::Mark, 505_000, 3), &none);
    let fired = submitted(&a);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].0, 1);
    assert_eq!(
        place_kind(&fired[0].1),
        OrderKind::Limit {
            price: px(511_000),
            size: Lots(1),
            tif: TimeInForce::Gtc
        }
    );
    let TriggerAction::Submit(t) = &a[0] else {
        panic!("submit expected")
    };
    assert_eq!(t.msg_id("BTCUSDTPERP"), "trigger:BTCUSDTPERP:mark:3:1");
    // a sell stop on the last price fires at or below
    let b = book.on_tick(tick(WorkingType::Contract, 490_000, 4), &none);
    let fired = submitted(&b);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].0, 2);
    assert_eq!(place_kind(&fired[0].1), market_buy_sell(4));
    // the same price again adds nothing: the order is gone
    assert!(
        book.on_tick(tick(WorkingType::Contract, 489_000, 5), &none)
            .is_empty()
    );
    assert_eq!(book.len(), 1);
    // a mark gap through two stops fires both in id order
    let mut two = TriggerBook::new();
    for (id, stop) in [(9, 500_000), (8, 501_000)] {
        two.insert(cond(
            id,
            1,
            Side::Buy,
            TriggerKind::Stop,
            stop,
            WorkingType::Mark,
            OrderSize::Lots(Lots(1)),
        ))
        .unwrap();
    }
    let ids: Vec<u64> = submitted(&two.on_tick(tick(WorkingType::Mark, 600_000, 1), &none))
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(ids, vec![8, 9]);
    // an order that is not armed does not fire
    let mut idle = TriggerBook::new();
    idle.insert(Conditional {
        armed: false,
        ..cond(
            1,
            1,
            Side::Buy,
            TriggerKind::Stop,
            1,
            WorkingType::Mark,
            OrderSize::Lots(Lots(1)),
        )
    })
    .unwrap();
    assert!(
        idle.on_tick(tick(WorkingType::Mark, 9, 1), &none)
            .is_empty()
    );
}

#[test]
fn tp_sl_groups_through_the_risk_service() {
    // FUT-8: TP and SL of one position cancel each other, a closePosition order takes the whole
    // position at trigger, and the group goes when the position goes flat.
    let m: u128 = 1;
    let long_pos = long(3, px(500_000));
    let positions = position_book(&[(m, long_pos)]);

    let mut book = TriggerBook::new();
    book.insert(cond(
        1,
        m,
        Side::Sell,
        TriggerKind::TakeProfit,
        520_000,
        WorkingType::Mark,
        OrderSize::ClosePosition,
    ))
    .unwrap();
    book.insert(cond(
        2,
        m,
        Side::Sell,
        TriggerKind::StopLoss,
        480_000,
        WorkingType::Mark,
        OrderSize::ClosePosition,
    ))
    .unwrap();
    // a second take-profit in the group is refused
    assert!(
        book.insert(cond(
            3,
            m,
            Side::Sell,
            TriggerKind::TakeProfit,
            530_000,
            WorkingType::Mark,
            OrderSize::ClosePosition,
        ))
        .is_err()
    );
    // the take-profit fires: the whole position, and the stop-loss is cancelled (OCO)
    let out = book.on_tick(tick(WorkingType::Mark, 520_000, 1), &positions);
    let fired = submitted(&out);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].0, 1);
    assert_eq!(place_kind(&fired[0].1), market_buy_sell(3));
    assert!(out.iter().any(|a| matches!(
        a,
        TriggerAction::Cancelled { order, reason: TriggerCancel::Oco } if order.id == OrderId(2)
    )));
    assert!(book.is_empty());

    // attached to a parent: unarmed until the parent fills, gone if the parent ends unfilled
    let child = |id: u64, trigger: TriggerKind, stop: u64| Conditional {
        parent: Some(OrderId(10)),
        armed: false,
        ..cond(
            id,
            m,
            Side::Sell,
            trigger,
            stop,
            WorkingType::Mark,
            OrderSize::Lots(Lots(3)),
        )
    };
    let mut kids = TriggerBook::new();
    kids.insert(child(11, TriggerKind::TakeProfit, 520_000))
        .unwrap();
    kids.insert(child(12, TriggerKind::StopLoss, 480_000))
        .unwrap();
    assert!(
        kids.on_tick(tick(WorkingType::Mark, 520_000, 1), &positions)
            .is_empty()
    );
    kids.on_parent_fill(OrderId(10));
    let out = kids.on_tick(tick(WorkingType::Mark, 480_000, 2), &positions);
    assert_eq!(submitted(&out).len(), 1);
    assert_eq!(submitted(&out)[0].0, 12);
    let mut gone = TriggerBook::new();
    gone.insert(child(11, TriggerKind::TakeProfit, 520_000))
        .unwrap();
    let ended = gone.on_parent_ended(OrderId(10));
    assert!(matches!(
        ended[..],
        [TriggerAction::Cancelled {
            reason: TriggerCancel::ParentCancelled,
            ..
        }]
    ));

    // the position goes flat: armed TP/SL go, a plain stop stays
    let mut flat = TriggerBook::new();
    flat.insert(cond(
        1,
        m,
        Side::Sell,
        TriggerKind::StopLoss,
        480_000,
        WorkingType::Mark,
        OrderSize::ClosePosition,
    ))
    .unwrap();
    flat.insert(cond(
        2,
        m,
        Side::Sell,
        TriggerKind::Stop,
        470_000,
        WorkingType::Mark,
        OrderSize::Lots(Lots(1)),
    ))
    .unwrap();
    assert!(flat.on_position(MemberId(m), &long_pos).is_empty());
    let out = flat.on_position(MemberId(m), &Position::FLAT);
    assert!(matches!(
        out[..],
        [TriggerAction::Cancelled {
            reason: TriggerCancel::PositionClosed,
            ..
        }]
    ));
    assert_eq!(flat.len(), 1);
    // a close-position order on a flat position is cancelled, not submitted (FUT-4)
    let mut stale = TriggerBook::new();
    stale
        .insert(cond(
            1,
            m,
            Side::Sell,
            TriggerKind::StopLoss,
            480_000,
            WorkingType::Mark,
            OrderSize::ClosePosition,
        ))
        .unwrap();
    let out = stale.on_tick(tick(WorkingType::Mark, 100, 1), &position_book(&[]));
    assert!(matches!(
        out[..],
        [TriggerAction::Cancelled {
            reason: TriggerCancel::ReduceOnly,
            ..
        }]
    ));
}

#[test]
fn conditional_order_would_trigger_immediately() {
    // FUT-9: a conditional order whose condition already holds on its working price is refused.
    let tiers = tiers();
    let position = long(2, px(500_000));
    let ctx = |trigger_price: Option<Ticks>, position: Position| Admission {
        tiers: &tiers,
        units: units(),
        position,
        leverage: lev(10),
        taker_fee_bps: 5,
        free_collateral: usdt(1_000_000),
        market_price: px(500_000),
        trigger_price,
    };
    let order = |side: Side, trigger: TriggerKind, stop: u64| PerpOrder {
        id: OrderId(1),
        member: MemberId(1),
        side,
        size: OrderSize::Lots(Lots(1)),
        reduce_only: false,
        kind: PerpOrderKind::Conditional {
            trigger,
            stop: px(stop),
            working_type: WorkingType::Mark,
            execution: Execution::Market,
        },
        parent: None,
    };
    // buy stop at or below the price: would fire now
    assert_eq!(
        admit_order(
            &order(Side::Buy, TriggerKind::Stop, 500_000),
            &ctx(Some(px(500_000)), Position::FLAT)
        ),
        Err(RiskError::WouldTrigger)
    );
    // one tick above the price: held
    assert!(matches!(
        admit_order(
            &order(Side::Buy, TriggerKind::Stop, 500_001),
            &ctx(Some(px(500_000)), Position::FLAT)
        ),
        Ok(Admitted::Trigger { .. })
    ));
    // sell stop-loss of a long at or above the price: would fire now
    assert_eq!(
        admit_order(
            &order(Side::Sell, TriggerKind::StopLoss, 500_001),
            &ctx(Some(px(500_000)), position)
        ),
        Err(RiskError::WouldTrigger)
    );
    // take-profit of a long below the price: would fire now
    assert_eq!(
        admit_order(
            &order(Side::Sell, TriggerKind::TakeProfit, 499_999),
            &ctx(Some(px(500_000)), position)
        ),
        Err(RiskError::WouldTrigger)
    );
    // no price known: held
    assert!(matches!(
        admit_order(
            &order(Side::Sell, TriggerKind::TakeProfit, 499_999),
            &ctx(None, position)
        ),
        Ok(Admitted::Trigger { .. })
    ));
    // a TP/SL on a flat position is refused as reduce-only (FUT-4)
    assert_eq!(
        admit_order(
            &order(Side::Sell, TriggerKind::TakeProfit, 600_000),
            &ctx(Some(px(500_000)), Position::FLAT)
        ),
        Err(RiskError::ReduceOnlyRejected)
    );
}

#[test]
fn reduce_only_fired_on_one_tick_are_sized_together() {
    // FUT-10: reduce-only orders fired on one tick are sized against each other in id order, so
    // together they never exceed the position; the one left with nothing is cancelled.
    let m: u128 = 1;
    let positions = position_book(&[(m, long(5, px(500_000)))]);
    let mut book = TriggerBook::new();
    for (id, lots) in [(1_u64, 3_u64), (2, 4), (3, 2)] {
        book.insert(Conditional {
            reduce_only: true,
            ..cond(
                id,
                m,
                Side::Sell,
                TriggerKind::Stop,
                480_000,
                WorkingType::Mark,
                OrderSize::Lots(Lots(lots)),
            )
        })
        .unwrap();
    }
    let out = book.on_tick(tick(WorkingType::Mark, 480_000, 1), &positions);
    let sizes: Vec<(u64, OrderKind)> = out
        .iter()
        .filter_map(|a| match a {
            TriggerAction::Submit(t) => Some((t.order.id.0, place_kind(&t.command))),
            TriggerAction::Cancelled { .. } => None,
        })
        .collect();
    // 5 lots held: order 1 takes 3, order 2 is cut to the 2 left, order 3 has nothing
    assert_eq!(
        sizes,
        vec![(1, market_buy_sell(3)), (2, market_buy_sell(2))]
    );
    assert!(out.iter().any(|a| matches!(
        a,
        TriggerAction::Cancelled { order, reason: TriggerCancel::ReduceOnly } if order.id == OrderId(3)
    )));
    // a reduce-only order on the wrong side of the position closes nothing
    let mut wrong = TriggerBook::new();
    wrong
        .insert(Conditional {
            reduce_only: true,
            ..cond(
                1,
                m,
                Side::Buy,
                TriggerKind::Stop,
                1,
                WorkingType::Mark,
                OrderSize::Lots(Lots(1)),
            )
        })
        .unwrap();
    let out = wrong.on_tick(tick(WorkingType::Mark, 9, 1), &positions);
    assert!(matches!(
        out[..],
        [TriggerAction::Cancelled {
            reason: TriggerCancel::ReduceOnly,
            ..
        }]
    ));
}
