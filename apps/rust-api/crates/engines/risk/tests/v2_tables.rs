//! RSK-40 table tests of futures v2 (OXB-10): risk-limit tiers (RSK-50), the cross account and its
//! liquidation settlement (RSK-51), and auto-deleveraging (RSK-52), against hand-computed cases.
//! Integer money only (EXC-10).
//!
//! Units as in `tables.rs`: tick 0.1, step 0.001, USDT scale 6, so one lot at one tick is 100
//! minor units; 1 BTC = 1 000 lots, 50 000 USDT = 500 000 ticks, 1 USDT = 1 000 000 minor units.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::many_single_char_names,
    clippy::assert_is_empty
)]

use std::collections::BTreeMap;

use oxb_engine_matching::{Command, OrderKind, TimeInForce};
use oxb_engine_risk::{
    Amount, Bracket, ContractUnits, CrossAccount, CrossLeg, CrossVerdict, Isolated, LiqAccount,
    LiqFlow, LiquidationConfig, LiquidationFill, LiquidationStage, Liquidator, Lots, MarginRatio,
    MarginTiers, MemberId, OrderRequest, Position, PriceTick, RiskError, Side, Ticks, TriggerBook,
    WorkingType, adl_deficit, adl_plan, adl_quintile, adl_ranking, adl_score, check_order, fee_on,
    needs_adl, settle_cross_liquidation_fill,
};

const USDT: i128 = 1_000_000;
const BTC: u64 = 1_000;

fn units() -> ContractUnits {
    ContractUnits::new(100).unwrap()
}

/// A price in ticks of 0.1 from whole USDT.
fn px(usdt: u64) -> Ticks {
    Ticks(usdt * 10)
}

fn usdt(n: i128) -> Amount {
    Amount::from_minor(n * USDT)
}

fn minor(n: i128) -> Amount {
    Amount::from_minor(n)
}

fn lev(x: u32) -> oxb_engine_risk::Leverage {
    oxb_engine_risk::Leverage::new(x).unwrap()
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

fn iso(position: Position, margin_usdt: i128, leverage: u32) -> Isolated {
    Isolated {
        position,
        margin: usdt(margin_usdt),
        leverage: lev(leverage),
    }
}

/// One bracket 20× / 0.5 %.
fn single() -> MarginTiers {
    MarginTiers::single(lev(20), 50).unwrap()
}

/// The seeded `BTCUSDTPERP` table of RSK-50: ≤ 50 000 20× / 0.5 %, ≤ 250 000 10× / 1 %,
/// ≤ 1 000 000 5× / 2.5 %, ≤ 5 000 000 3× / 5 %, above 2× / 10 %.
fn btc_tiers() -> MarginTiers {
    let b = |cap: Option<i128>, l: u32, mmr: u32| Bracket {
        notional_cap: cap.map(usdt),
        max_leverage: lev(l),
        mmr_bps: mmr,
    };
    MarginTiers::new(vec![
        b(Some(50_000), 20, 50),
        b(Some(250_000), 10, 100),
        b(Some(1_000_000), 5, 250),
        b(Some(5_000_000), 3, 500),
        b(None, 2, 1_000),
    ])
    .unwrap()
}

/// The seeded `ETHUSDTPERP` table of RSK-50.
fn eth_tiers() -> MarginTiers {
    let b = |cap: Option<i128>, l: u32, mmr: u32| Bracket {
        notional_cap: cap.map(usdt),
        max_leverage: lev(l),
        mmr_bps: mmr,
    };
    MarginTiers::new(vec![
        b(Some(25_000), 20, 50),
        b(Some(100_000), 10, 100),
        b(Some(500_000), 5, 250),
        b(Some(2_000_000), 3, 500),
        b(None, 2, 1_000),
    ])
    .unwrap()
}

fn mark(price: Ticks, seq: u64) -> PriceTick {
    PriceTick {
        source: WorkingType::Mark,
        price,
        seq,
    }
}

// ---------------------------------------------------------------------------------------------
// Risk-limit tiers (RSK-50, RSK-6, RSK-7, RSK-10, RSK-13)
// ---------------------------------------------------------------------------------------------

#[test]
fn tiers_seeded_tables_are_valid_and_start_at_twenty_times() {
    let btc = btc_tiers();
    let eth = eth_tiers();
    assert_eq!(btc.max_leverage(), lev(20));
    assert_eq!(eth.max_leverage(), lev(20));
    assert_eq!(btc.brackets().count(), 5);
    assert_eq!(
        btc.brackets().map(|b| b.mmr_bps).collect::<Vec<_>>(),
        vec![50, 100, 250, 500, 1_000]
    );
    assert_eq!(
        eth.brackets()
            .map(|b| b.notional_cap.map(Amount::minor))
            .collect::<Vec<_>>(),
        vec![
            Some(25_000 * USDT),
            Some(100_000 * USDT),
            Some(500_000 * USDT),
            Some(2_000_000 * USDT),
            None
        ]
    );
}

#[test]
fn tiers_bracket_of_a_notional_edges_inclusive() {
    let t = btc_tiers();
    for (notional, max, mmr) in [
        (usdt(1), 20, 50),
        (usdt(50_000), 20, 50),
        (minor(50_000 * USDT + 1), 10, 100),
        (usdt(250_000), 10, 100),
        (minor(250_000 * USDT + 1), 5, 250),
        (usdt(1_000_000), 5, 250),
        (minor(1_000_000 * USDT + 1), 3, 500),
        (usdt(5_000_000), 3, 500),
        (minor(5_000_000 * USDT + 1), 2, 1_000),
        (usdt(100_000_000), 2, 1_000),
    ] {
        let b = t.bracket(notional).unwrap();
        assert_eq!(
            (b.max_leverage, b.mmr_bps),
            (lev(max), mmr),
            "{}",
            notional.minor()
        );
    }
}

#[test]
fn tiers_maintenance_margin_per_bracket_is_continuous_at_every_edge() {
    // offsets (RSK-6): 250, 4 000, 29 000, 279 000 USDT
    let t = btc_tiers();
    for (notional, mm) in [
        (50_000, 250),        // 0.5 %
        (100_000, 750),       // 1 % − 250
        (250_000, 2_250),     // 1 % − 250 = 2.5 % − 4 000
        (500_000, 8_500),     // 2.5 % − 4 000
        (1_000_000, 21_000),  // 2.5 % − 4 000 = 5 % − 29 000
        (5_000_000, 221_000), // 5 % − 29 000 = 10 % − 279 000
        (10_000_000, 721_000),
    ] {
        assert_eq!(
            t.maintenance_margin(usdt(notional)).unwrap(),
            usdt(mm),
            "{notional}"
        );
    }
    // one minor unit past each edge adds at most one minor unit (rounded up)
    for edge in [50_000, 250_000, 1_000_000, 5_000_000] {
        let at = t.maintenance_margin(usdt(edge)).unwrap().minor();
        let past = t
            .maintenance_margin(minor(edge * USDT + 1))
            .unwrap()
            .minor();
        assert_eq!(past - at, 1, "{edge}");
    }
}

#[test]
fn tiers_a_position_growing_into_a_higher_bracket_takes_its_mmr() {
    let t = btc_tiers();
    // 1 BTC at 50 000: notional 50 000, bracket 1, MM 250
    let small = iso(long(BTC, px(50_000)), 2_500, 20);
    let r = small.margin_ratio(&t, units(), px(50_000)).unwrap();
    assert_eq!(r.maintenance, usdt(250));
    // 4 BTC at 50 000: notional 200 000, bracket 2 (1 %), MM 1 750
    let big = iso(long(4 * BTC, px(50_000)), 20_000, 10);
    let r = big.margin_ratio(&t, units(), px(50_000)).unwrap();
    assert_eq!(r.maintenance, usdt(1_750));
    // the same position marked down to 12 500 falls back to bracket 1: MM 250
    let r = big.margin_ratio(&t, units(), px(12_500)).unwrap();
    assert_eq!(r.maintenance, usdt(250));
}

#[test]
fn tiers_order_admission_rejects_an_order_crossing_into_a_lower_leverage_tier() {
    let t = btc_tiers();
    let req = |lots: u64, leverage: u32, side: Side| OrderRequest {
        side,
        price: px(50_000),
        size: Lots(lots),
        leverage: lev(leverage),
        taker_fee_bps: 5,
        reduce_only: false,
    };
    let plenty = usdt(10_000_000);
    // 1 BTC at 20×: 50 000, the top of bracket 1
    assert!(
        check_order(
            &t,
            units(),
            &Position::FLAT,
            &req(BTC, 20, Side::Buy),
            plenty
        )
        .is_ok()
    );
    // 1.001 BTC at 20× crosses into bracket 2 (≤ 10×)
    assert_eq!(
        check_order(
            &t,
            units(),
            &Position::FLAT,
            &req(BTC + 1, 20, Side::Buy),
            plenty
        ),
        Err(RiskError::LeverageTooHigh)
    );
    // an add counts the position: 1 BTC held + 0.001 at 20× leaves 50 050
    assert_eq!(
        check_order(
            &t,
            units(),
            &long(BTC, px(50_000)),
            &req(1, 20, Side::Buy),
            plenty
        ),
        Err(RiskError::LeverageTooHigh)
    );
    // a close opens nothing, so no bracket check
    assert!(
        check_order(
            &t,
            units(),
            &long(5 * BTC, px(50_000)),
            &req(BTC, 20, Side::Sell),
            plenty
        )
        .is_ok()
    );
    // a flip counts only the lots it opens: 1 BTC long, sell 2 BTC at 20× opens 1 BTC short
    assert!(
        check_order(
            &t,
            units(),
            &long(BTC, px(50_000)),
            &req(2 * BTC, 20, Side::Sell),
            plenty
        )
        .is_ok()
    );
    // 10× takes 5 BTC (250 000), not 5.001
    assert!(
        check_order(
            &t,
            units(),
            &Position::FLAT,
            &req(5 * BTC, 10, Side::Buy),
            plenty
        )
        .is_ok()
    );
    assert_eq!(
        check_order(
            &t,
            units(),
            &Position::FLAT,
            &req(5 * BTC + 1, 10, Side::Buy),
            plenty
        ),
        Err(RiskError::LeverageTooHigh)
    );
}

#[test]
fn tiers_max_notional_of_a_leverage_is_the_last_bracket_that_allows_it() {
    // compat maxNotionalValue (RSK-50): the cap of the last bracket whose max leverage ≥ it
    let t = btc_tiers();
    for (leverage, cap) in [
        (20, Some(50_000)),
        (11, Some(50_000)),
        (10, Some(250_000)),
        (5, Some(1_000_000)),
        (4, Some(1_000_000)),
        (3, Some(5_000_000)),
        (2, None),
        (1, None),
    ] {
        let found = t
            .brackets()
            .filter(|b| b.max_leverage >= lev(leverage))
            .last()
            .unwrap()
            .notional_cap;
        assert_eq!(found, cap.map(usdt), "{leverage}×");
        match cap {
            Some(c) => {
                assert_eq!(t.check_leverage(lev(leverage), usdt(c)), Ok(()));
                assert_eq!(
                    t.check_leverage(lev(leverage), minor(c * USDT + 1)),
                    Err(RiskError::LeverageTooHigh)
                );
            }
            None => assert_eq!(t.check_leverage(lev(leverage), usdt(1_000_000_000)), Ok(())),
        }
    }
}

#[test]
fn tiers_set_leverage_checks_the_bracket_of_the_notional_at_mark() {
    let t = btc_tiers();
    // a short of 4 BTC at 50 000 = 200 000: bracket 2, at most 10×
    let mut p = iso(short(4 * BTC, px(50_000)), 20_000, 10);
    assert_eq!(
        p.set_leverage(&t, units(), px(50_000), lev(11), usdt(1_000_000)),
        Err(RiskError::LeverageTooHigh)
    );
    assert_eq!(p.leverage, lev(10));
    // marked at 12 500 (in profit) the notional is 50 000, bracket 1: 20× is taken
    assert!(
        p.set_leverage(&t, units(), px(12_500), lev(20), usdt(0))
            .is_ok()
    );
    assert_eq!(p.leverage, lev(20));
}

#[test]
fn tiers_liquidation_price_uses_the_bracket_of_the_notional_at_that_price() {
    // 10 BTC long at 50 000 (500 000, bracket 3: 5×, 2.5 %, offset 4 000), margin 100 000:
    // MM(P) = 0.25 P − 4 000, equity = 10 P − 400 000; MM ≥ equity up to P = 40 615.3
    let t = btc_tiers();
    let p = iso(long(10 * BTC, px(50_000)), 100_000, 5);
    let liq = p.liquidation_price(&t, units()).unwrap().unwrap();
    assert_eq!(liq, Ticks(406_153));
    assert!(p.margin_ratio(&t, units(), liq).unwrap().is_liquidatable());
    assert!(
        !p.margin_ratio(&t, units(), Ticks(liq.0 + 1))
            .unwrap()
            .is_liquidatable()
    );
    // the bracket table puts it higher than one bracket of 0.5 % would
    let flat_rate = p.liquidation_price(&single(), units()).unwrap().unwrap();
    assert!(liq > flat_rate, "{liq:?} vs {flat_rate:?}");
    // the bankruptcy price does not depend on the tiers: (500 000 − 100 000) / 10 = 40 000
    assert_eq!(p.bankruptcy_price(units()).unwrap(), Some(px(40_000)));
}

// ---------------------------------------------------------------------------------------------
// Cross account (RSK-51)
// ---------------------------------------------------------------------------------------------

fn leg(position: Isolated, at: Option<Ticks>) -> CrossLeg {
    CrossLeg::at(position, &single(), units(), at).unwrap()
}

#[test]
fn cross_account_ratio_counts_the_wallet_and_every_leg() {
    // BTC long 1 at 50 000 margin 5 000 and ETH-like short 1 at 50 000 margin 5 000, both
    // marked at 46 000: equities 1 000 and 9 000, MM 230 each; wallet 100
    let a = leg(iso(long(BTC, px(50_000)), 5_000, 10), Some(px(46_000)));
    let b = leg(iso(short(BTC, px(50_000)), 5_000, 10), Some(px(46_000)));
    assert_eq!(
        a.ratio,
        MarginRatio {
            maintenance: usdt(230),
            equity: usdt(1_000)
        }
    );
    let account = CrossAccount::new(usdt(100), [("BTC", a), ("ETH", b)]);
    let ratio = account.ratio().unwrap();
    assert_eq!(ratio.maintenance, usdt(460));
    assert_eq!(ratio.equity, usdt(10_100));
    // ⌈460 × 10 000 / 10 100⌉ = 456 bps
    assert_eq!(ratio.bps(), Some(456));
    assert!(!ratio.is_liquidatable());
    // the worst leg is the one with the largest own ratio: BTC (2 300 bps) before ETH (256)
    assert_eq!(account.worst(), Some("BTC"));
    let v = account.verdict("BTC").unwrap().unwrap();
    assert_eq!(
        v,
        CrossVerdict {
            liquidatable: false,
            ratio_bps: Some(456),
            backing: usdt(9_100),
        }
    );
    // what backs ETH is the wallet and BTC's equity
    assert_eq!(
        account.verdict("ETH").unwrap().unwrap().backing,
        usdt(1_100)
    );
    assert_eq!(account.verdict("SOL").unwrap(), None);
}

#[test]
fn cross_account_the_wallet_keeps_a_leg_the_isolated_rule_would_liquidate() {
    // long 1 at 50 000, margin 5 000, mark 45 100: equity 100, MM 225.5 → isolated liquidatable
    let p = iso(long(BTC, px(50_000)), 5_000, 10);
    assert!(
        p.margin_ratio(&single(), units(), px(45_100))
            .unwrap()
            .is_liquidatable()
    );
    let safe = CrossAccount::new(usdt(200), [("BTC", leg(p, Some(px(45_100))))]);
    let v = safe.verdict("BTC").unwrap().unwrap();
    assert!(!v.liquidatable);
    assert_eq!(v.backing, usdt(200));
    // with no wallet the account is the leg: liquidatable, nothing behind it
    let alone = CrossAccount::new(Amount::ZERO, [("BTC", leg(p, Some(px(45_100))))]);
    let v = alone.verdict("BTC").unwrap().unwrap();
    assert!(v.liquidatable);
    assert_eq!(v.backing, Amount::ZERO);
    // a negative wallet counts as zero
    assert_eq!(
        CrossAccount::new(usdt(-1_000), [("BTC", leg(p, Some(px(45_100))))])
            .ratio()
            .unwrap(),
        alone.ratio().unwrap()
    );
}

#[test]
fn cross_account_worst_leg_equity_below_zero_first_then_ratio_then_key() {
    let underwater = leg(iso(long(BTC, px(50_000)), 5_000, 10), Some(px(44_000))); // equity −1 000
    let thin = leg(iso(long(BTC, px(50_000)), 5_000, 10), Some(px(45_100))); // 2 255 bps
    let thick = leg(iso(short(BTC, px(50_000)), 5_000, 10), Some(px(45_100))); // in profit
    let account = CrossAccount::new(usdt(50_000), [("A", thin), ("B", underwater), ("C", thick)]);
    assert_eq!(account.worst(), Some("B"));
    // the account is safe (the wallet backs it): no leg is liquidatable
    for k in ["A", "B", "C"] {
        assert!(!account.verdict(k).unwrap().unwrap().liquidatable, "{k}");
    }
    // ties go to the lowest key
    let tie = CrossAccount::new(Amount::ZERO, [("Y", thin), ("X", thin)]);
    assert_eq!(tie.worst(), Some("X"));
    let v = tie.verdict("X").unwrap().unwrap();
    assert!(v.liquidatable);
    // X's backing is Y's equity
    assert_eq!(v.backing, thin.ratio.equity);
    assert!(!tie.verdict("Y").unwrap().unwrap().liquidatable);
}

#[test]
fn cross_account_drops_flat_legs_and_counts_a_leg_without_mark_at_entry() {
    let flat = leg(
        Isolated {
            position: Position::FLAT,
            margin: Amount::ZERO,
            leverage: lev(10),
        },
        None,
    );
    let unmarked = leg(iso(long(BTC, px(50_000)), 5_000, 10), None);
    // no mark yet: MM of the entry value (250), equity the margin
    assert_eq!(
        unmarked.ratio,
        MarginRatio {
            maintenance: usdt(250),
            equity: usdt(5_000)
        }
    );
    let account = CrossAccount::new(Amount::ZERO, [("A", flat), ("B", unmarked)]);
    assert_eq!(account.legs().count(), 1);
    assert_eq!(account.verdict("A").unwrap(), None);
    assert_eq!(account.ratio().unwrap().bps(), Some(500));
    // an account with no open leg has no worst leg
    assert_eq!(CrossAccount::new(usdt(1), [("A", flat)]).worst(), None);
}

/// Σ of the five accounts nets to zero (LED-3) and every posting moves a positive amount.
fn assert_cross_balanced(s: &oxb_engine_risk::FillSettlement) {
    let sum: i128 = [
        LiqAccount::PositionMargin,
        LiqAccount::Counterparty,
        LiqAccount::Fees,
        LiqAccount::Insurance,
        LiqAccount::Wallet,
    ]
    .iter()
    .map(|a| s.net(*a).minor())
    .sum();
    assert_eq!(sum, 0, "{:?}", s.postings);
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
}

fn cross_fill(
    p: &Isolated,
    at: Ticks,
    lots: u64,
    wallet: i128,
    fund: i128,
) -> oxb_engine_risk::FillSettlement {
    let notional = units().value(at, Lots(lots)).unwrap();
    settle_cross_liquidation_fill(
        p,
        units(),
        LiquidationFill {
            price: at,
            size: Lots(lots),
            trading_fee: fee_on(notional, 5).unwrap(),
        },
        50,
        minor(wallet),
        minor(fund),
    )
    .unwrap()
}

fn flows(s: &oxb_engine_risk::FillSettlement) -> Vec<(LiqAccount, LiqAccount, LiqFlow, i128)> {
    s.postings
        .iter()
        .map(|p| (p.from, p.to, p.flow, p.amount.minor()))
        .collect()
}

#[test]
fn cross_settlement_the_wallet_pays_before_the_fund() {
    use LiqAccount::{Counterparty, Fees, Insurance, PositionMargin, Wallet};
    // long 1 at 50 000, margin 5 000, closed at 44 000: loss 6 000, fee 22, liquidation fee 220
    let p = iso(long(BTC, px(50_000)), 5_000, 10);
    let s = cross_fill(&p, px(44_000), BTC, 10_000 * USDT, 0);
    assert_eq!(
        flows(&s),
        vec![
            (PositionMargin, Counterparty, LiqFlow::Loss, 5_000 * USDT),
            (Wallet, Counterparty, LiqFlow::Loss, 1_000 * USDT),
            (Wallet, Fees, LiqFlow::TradingFee, 22 * USDT),
            (Wallet, Insurance, LiqFlow::LiquidationFee, 220 * USDT),
        ]
    );
    assert_eq!(s.insurance_delta, usdt(220));
    assert_eq!(s.shortfall, Amount::ZERO);
    assert!(s.after.position.is_flat());
    assert_eq!(s.after.margin, Amount::ZERO);
    assert_eq!(s.net(Wallet), usdt(-1_242));
    assert_cross_balanced(&s);
}

#[test]
fn cross_settlement_a_short_wallet_leaves_the_rest_to_the_fund_and_a_shortfall() {
    use LiqAccount::{Counterparty, Fees, Insurance, PositionMargin, Wallet};
    let p = iso(long(BTC, px(50_000)), 5_000, 10);
    // wallet 500: loss 5 000 margin + 500 wallet + 500 fund; fee 22 from the fund; nothing left
    // for the liquidation fee; the fund held 100: it ends at −422, a shortfall of 422
    let s = cross_fill(&p, px(44_000), BTC, 500 * USDT, 100 * USDT);
    assert_eq!(
        flows(&s),
        vec![
            (PositionMargin, Counterparty, LiqFlow::Loss, 5_000 * USDT),
            (Wallet, Counterparty, LiqFlow::Loss, 500 * USDT),
            (Insurance, Counterparty, LiqFlow::LossCover, 500 * USDT),
            (Insurance, Fees, LiqFlow::FeeCover, 22 * USDT),
        ]
    );
    assert_eq!(s.insurance_delta, usdt(-522));
    assert_eq!(s.shortfall, usdt(422));
    assert!(s.is_shortfall());
    assert_cross_balanced(&s);
    // a fund that holds the covers is no shortfall
    let s = cross_fill(&p, px(44_000), BTC, 500 * USDT, 522 * USDT);
    assert_eq!(s.shortfall, Amount::ZERO);
}

#[test]
fn cross_settlement_a_full_close_returns_the_rest_of_the_margin_to_the_wallet() {
    use LiqAccount::{Counterparty, Fees, Insurance, PositionMargin, Wallet};
    // closed at 49 000: loss 1 000, fee 24.5, liquidation fee 245 from the margin, 3 730.5 back
    let p = iso(long(BTC, px(50_000)), 5_000, 10);
    let s = cross_fill(&p, px(49_000), BTC, 0, 0);
    assert_eq!(
        flows(&s),
        vec![
            (PositionMargin, Counterparty, LiqFlow::Loss, 1_000 * USDT),
            (PositionMargin, Fees, LiqFlow::TradingFee, 24_500_000),
            (
                PositionMargin,
                Insurance,
                LiqFlow::LiquidationFee,
                245 * USDT
            ),
            (PositionMargin, Wallet, LiqFlow::Remainder, 3_730_500_000),
        ]
    );
    assert_eq!(s.insurance_delta, usdt(245));
    assert_eq!(s.net(PositionMargin), usdt(-5_000));
    assert_cross_balanced(&s);
}

#[test]
fn cross_settlement_a_partial_fill_keeps_the_margin_and_touches_no_wallet() {
    let p = iso(long(BTC, px(50_000)), 5_000, 10);
    // half at 44 000: loss 3 000, fee 11 from the margin; no liquidation fee
    let s = cross_fill(&p, px(44_000), 500, 10_000 * USDT, 0);
    assert_eq!(s.after.position.size(), Lots(500));
    assert_eq!(s.after.margin, usdt(1_989));
    assert_eq!(s.net(LiqAccount::Wallet), Amount::ZERO);
    assert_eq!(s.insurance_delta, Amount::ZERO);
    assert_cross_balanced(&s);
    // a short in profit: the profit goes to the margin, the rest back to the wallet
    let q = iso(short(BTC, px(50_000)), 5_000, 10);
    let s = cross_fill(&q, px(49_000), BTC, 0, 0);
    assert_eq!(s.realized_pnl, usdt(1_000));
    // 5 000 + 1 000 − 24.5 − 245 = 5 730.5 to the wallet
    assert_eq!(s.net(LiqAccount::Wallet), minor(5_730_500_000));
    assert_cross_balanced(&s);
}

#[test]
fn cross_settlement_refusals() {
    let p = iso(long(BTC, px(50_000)), 5_000, 10);
    let fill = |lots: u64, fee: i128| LiquidationFill {
        price: px(49_000),
        size: Lots(lots),
        trading_fee: minor(fee),
    };
    assert_eq!(
        settle_cross_liquidation_fill(&p, units(), fill(BTC + 1, 0), 50, usdt(1), usdt(0)),
        Err(RiskError::NotClosing)
    );
    assert_eq!(
        settle_cross_liquidation_fill(&p, units(), fill(BTC, -1), 50, usdt(1), usdt(0)),
        Err(RiskError::ZeroAmount)
    );
    let flat = Isolated {
        position: Position::FLAT,
        ..p
    };
    assert_eq!(
        settle_cross_liquidation_fill(&flat, units(), fill(1, 0), 50, usdt(1), usdt(0)),
        Err(RiskError::NoPosition)
    );
}

/// The cross verdicts of one member's legs at `marks` (the risk service's job, RSK-51).
fn verdicts(
    wallet: i128,
    legs: &[(&'static str, Isolated)],
    marks: &BTreeMap<&str, Ticks>,
) -> BTreeMap<&'static str, CrossVerdict> {
    let account = CrossAccount::new(
        usdt(wallet),
        legs.iter()
            .map(|(k, p)| (*k, leg(*p, marks.get(k).copied()))),
    );
    legs.iter()
        .filter_map(|(k, _)| account.verdict(*k).unwrap().map(|v| (*k, v)))
        .collect()
}

#[test]
fn cross_liquidation_follows_the_account_verdict_worst_leg_first() {
    let m = MemberId(1);
    let other = MemberId(2);
    let cfg = LiquidationConfig {
        partial_bps: 0, // full closes only, to follow the legs
        ..LiquidationConfig::default()
    };
    let mut liq_a = Liquidator::new(cfg);
    let mut liq_b = Liquidator::new(cfg);
    let mut triggers = TriggerBook::new();
    // two cross legs of member 1: A long 1 at 50 000 margin 2 500 (20×), B long 1 at 50 000
    // margin 5 000 (10×); wallet 0
    let a = iso(long(BTC, px(50_000)), 2_500, 20);
    let b = iso(long(BTC, px(50_000)), 5_000, 10);
    let legs = [("A", a), ("B", b)];
    // both at 47 000: equities −500 and 2 000, MM 235 each; account 470 / 1 500 → safe,
    // though A alone is past its bankruptcy price
    let marks = BTreeMap::from([("A", px(47_000)), ("B", px(47_000))]);
    let v = verdicts(0, &legs, &marks);
    assert!(!v["A"].liquidatable && !v["B"].liquidatable);
    let positions_a = BTreeMap::from([(m, a)]);
    let cross_a = BTreeMap::from([(m, v["A"])]);
    assert!(
        liq_a
            .on_mark_with(
                mark(px(47_000), 1),
                &single(),
                units(),
                &positions_a,
                &cross_a,
                &mut triggers
            )
            .unwrap()
            .is_empty(),
        "the account backs A"
    );
    // isolated, the same position is liquidated on that tick
    let mut iso_liq = Liquidator::new(cfg);
    assert_eq!(
        iso_liq
            .on_mark(
                mark(px(47_000), 1),
                &single(),
                units(),
                &positions_a,
                &mut triggers
            )
            .unwrap()
            .len(),
        1
    );

    // both at 45 500: equities −2 000 and 500, MM 227.5 each; account equity −1 500 → liquidatable;
    // A (equity ≤ 0) is the worst: only A's symbol liquidates it, B's tick leaves B
    let marks = BTreeMap::from([("A", px(45_500)), ("B", px(45_500))]);
    let v = verdicts(0, &legs, &marks);
    assert!(v["A"].liquidatable);
    assert!(!v["B"].liquidatable);
    assert_eq!(v["A"].ratio_bps, None);
    let positions_b = BTreeMap::from([(m, b), (other, iso(long(BTC, px(50_000)), 50_000, 1))]);
    let cross_b = BTreeMap::from([(m, v["B"])]);
    assert!(
        liq_b
            .on_mark_with(
                mark(px(45_500), 2),
                &single(),
                units(),
                &positions_b,
                &cross_b,
                &mut triggers
            )
            .unwrap()
            .is_empty()
    );
    let out = liq_a
        .on_mark_with(
            mark(px(45_500), 2),
            &single(),
            units(),
            &positions_a,
            &BTreeMap::from([(m, v["A"])]),
            &mut triggers,
        )
        .unwrap();
    assert_eq!(out.len(), 1);
    let l = &out[0];
    assert_eq!(
        (l.member, l.stage, l.ratio_bps),
        (m, LiquidationStage::Full, None)
    );
    // backing max(0, −1 500 − (−2 000)) = 500: bankruptcy of margin 3 000 = 47 000
    assert_eq!(v["A"].backing, usdt(500));
    assert_eq!(l.bankruptcy_price, Some(px(47_000)));
    match l.close {
        Command::Place(o) => {
            assert_eq!(o.side, Side::Sell);
            assert_eq!(
                o.kind,
                OrderKind::Limit {
                    price: px(47_000),
                    size: Lots(BTC),
                    tif: TimeInForce::Ioc
                }
            );
        }
        ref other => panic!("{other:?}"),
    }

    // once A is closed the account is B alone: B (equity 500 vs MM 227.5) is safe, so B's next
    // tick sends nothing
    let v = verdicts(0, &[("B", b)], &marks);
    assert!(!v["B"].liquidatable);
    assert!(
        liq_b
            .on_mark_with(
                mark(px(45_500), 3),
                &single(),
                units(),
                &positions_b,
                &BTreeMap::from([(m, v["B"])]),
                &mut triggers
            )
            .unwrap()
            .is_empty()
    );
}

// ---------------------------------------------------------------------------------------------
// ADL (RSK-52)
// ---------------------------------------------------------------------------------------------

#[test]
fn adl_deficit_is_the_equity_below_zero_at_mark() {
    let p = iso(long(BTC, px(50_000)), 5_000, 10);
    assert_eq!(adl_deficit(&p, units(), px(44_000)).unwrap(), usdt(1_000));
    assert_eq!(adl_deficit(&p, units(), px(45_000)).unwrap(), Amount::ZERO);
    assert_eq!(adl_deficit(&p, units(), px(46_000)).unwrap(), Amount::ZERO);
    let s = iso(short(BTC, px(50_000)), 5_000, 10);
    assert_eq!(adl_deficit(&s, units(), px(56_500)).unwrap(), usdt(1_500));
    let flat = Isolated {
        position: Position::FLAT,
        ..p
    };
    assert_eq!(adl_deficit(&flat, units(), px(1)).unwrap(), Amount::ZERO);
}

#[test]
fn adl_needed_only_for_a_market_close_the_fund_cannot_cover() {
    let d = usdt(1_000);
    assert!(needs_adl(LiquidationStage::FullMarket, d, usdt(999)));
    assert!(needs_adl(LiquidationStage::FullMarket, d, usdt(-5)));
    assert!(!needs_adl(LiquidationStage::FullMarket, d, usdt(1_000)));
    assert!(!needs_adl(
        LiquidationStage::FullMarket,
        Amount::ZERO,
        usdt(-5)
    ));
    assert!(!needs_adl(LiquidationStage::Full, d, Amount::ZERO));
    assert!(!needs_adl(LiquidationStage::Partial, d, Amount::ZERO));
}

#[test]
fn adl_score_is_pnl_share_times_effective_leverage() {
    // short 1 at 50 000, margin 5 000, mark 44 000: uPnL 6 000 → 12 % = 12 000 000;
    // notional 44 000 / equity 11 000 = 4× = 40 000
    let s = iso(short(BTC, px(50_000)), 5_000, 10);
    assert_eq!(
        adl_score(&s, units(), px(44_000)).unwrap(),
        Some(12_000_000 * 40_000)
    );
    // at 20× (margin 2 500): equity 8 500, ⌊44 000 × 10⁴ / 8 500⌋ = 51 764
    let s20 = iso(short(BTC, px(50_000)), 2_500, 20);
    assert_eq!(
        adl_score(&s20, units(), px(44_000)).unwrap(),
        Some(12_000_000 * 51_764)
    );
    // not in profit, at break-even, flat: no score
    assert_eq!(adl_score(&s, units(), px(50_000)).unwrap(), None);
    assert_eq!(adl_score(&s, units(), px(51_000)).unwrap(), None);
    let flat = Isolated {
        position: Position::FLAT,
        ..s
    };
    assert_eq!(adl_score(&flat, units(), px(44_000)).unwrap(), None);
}

#[test]
fn adl_ranking_highest_score_first_ties_by_key_losers_out() {
    let at = px(44_000);
    let ten = iso(short(BTC, px(50_000)), 5_000, 10);
    let twenty = iso(short(BTC, px(50_000)), 2_500, 20);
    // entered at 48 000, margin 4 800: share ⌊4 000 × 10⁸ / 48 000⌋ = 8 333 333, leverage 5×
    let later = iso(short(BTC, px(48_000)), 4_800, 10);
    let loser = iso(short(BTC, px(40_000)), 4_000, 10);
    let ranked = adl_ranking(
        [
            ((3_u8, 0_u8), ten),
            ((1, 0), twenty),
            ((2, 0), later),
            ((4, 0), loser),
            ((0, 2), ten), // same score as (3, 0): the lower key first
        ],
        units(),
        at,
    )
    .unwrap();
    let keys: Vec<_> = ranked.iter().map(|(k, _, _)| *k).collect();
    assert_eq!(keys, vec![(1, 0), (0, 2), (3, 0), (2, 0)]);
    assert_eq!(ranked[3].2, 8_333_333 * 50_000);
    // the caller's order does not change the queue
    let again = adl_ranking(
        [
            ((2_u8, 0_u8), later),
            ((0, 2), ten),
            ((4, 0), loser),
            ((1, 0), twenty),
            ((3, 0), ten),
        ],
        units(),
        at,
    )
    .unwrap();
    assert_eq!(again, ranked);
}

#[test]
fn adl_quintile_buckets_of_the_queue() {
    let of = |count: usize| {
        (0..=count)
            .map(|i| adl_quintile(i, count))
            .collect::<Vec<_>>()
    };
    assert_eq!(of(10), vec![5, 5, 4, 4, 3, 3, 2, 2, 1, 1, 0]);
    assert_eq!(of(5), vec![5, 4, 3, 2, 1, 0]);
    assert_eq!(of(3), vec![5, 4, 2, 0]);
    assert_eq!(of(1), vec![5, 0]);
    assert_eq!(of(0), vec![0]);
}

#[test]
fn adl_plan_takes_in_queue_order_until_the_size_is_matched() {
    let at = px(44_000);
    let a = iso(short(BTC, px(50_000)), 2_500, 20);
    let b = iso(short(BTC, px(50_000)), 5_000, 10);
    let c = iso(short(300, px(50_000)), 1_500, 10);
    let ranked = adl_ranking([(1_u8, a), (2, b), (3, c)], units(), at).unwrap();
    assert_eq!(
        adl_plan(Lots(1_500), &ranked),
        vec![(1, Lots(1_000)), (2, Lots(500))]
    );
    // a queue shorter than the size gives what it holds; the rest is left for the next tick
    assert_eq!(
        adl_plan(Lots(5_000), &ranked),
        vec![(1, Lots(1_000)), (2, Lots(1_000)), (3, Lots(300))]
    );
    assert!(adl_plan(Lots(0), &ranked).is_empty());
    assert!(adl_plan(Lots(1_000), &[] as &[(u8, Isolated, i128)]).is_empty());
}
