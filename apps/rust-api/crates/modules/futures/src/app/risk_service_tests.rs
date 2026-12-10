//! RSK-40 tests of the risk service's v2 decisions (OXB-10.6): cross verdicts over a recorded
//! mark set (RSK-51, RSK-54), the ADL decision of a market-close stage (RSK-52), and the replay
//! of a recorded decision from its record alone, whatever the newest marks the service holds.
//!
//! Units: tick 0.1, step 0.001, USDT scale 6 (one lot at one tick = 100 minor units), so
//! 1 BTC = 1 000 lots and 50 000 USDT = 500 000 ticks.

use std::collections::{BTreeMap, BTreeSet};

use super::CrossHolder;
use crate::domain::{
    AdlLeg, OrderType, PositionSide, PositionState, Side as FutSide, TriggerDecision,
    TriggerExpiry, TriggerOrder, WorkingType as FutWorking,
};
use oxb_engine_matching::{Command, MemberId, OrderKind, Symbol, Ticks};
use oxb_engine_risk::{
    ContractUnits, Isolated, Liquidation, LiquidationConfig, LiquidationStage, Liquidator,
    MarginTiers, PriceTick, TriggerBook, WorkingType,
};
use uuid::Uuid;

use super::risk_service::LiqSymbol;
use super::risk_service_adl::{RiskDecision, decide};
use super::risk_service_cross::{CrossVerdicts, MarkSet, RecordedMark, mark_set, verdicts};
use super::risk_service_hedge::{HedgeLiquidators, HedgePositions};

const USDT: i128 = 1_000_000;
const BTC: i64 = 1_000;
const AAA: &str = "AAAUSDTPERP";
const BBB: &str = "BBBUSDTPERP";

fn config() -> LiquidationConfig {
    // full closes only: tick 1 a full close at the bankruptcy price, tick 2 a market close
    LiquidationConfig {
        partial_bps: 0,
        ..LiquidationConfig::default()
    }
}

fn liq_symbol(symbol: &str, last: Option<(u64, u64)>) -> LiqSymbol {
    LiqSymbol {
        shard: 0,
        symbol: Symbol::new(symbol).unwrap(),
        tiers: MarginTiers::single(oxb_engine_risk::Leverage::new(20).unwrap(), 50).unwrap(),
        units: ContractUnits::new(100).unwrap(),
        liquidator: Liquidator::restore(config(), 1, []),
        last_mark: last.map(|(usdt, seq)| RecordedMark {
            mark: usdt * 10,
            seq,
        }),
        hedge: HedgeLiquidators::new(config(), 1),
        sent: BTreeMap::new(),
    }
}

/// The service's state with the newest mark it ran of each symbol, `(USDT, seq)`.
fn state(aaa: Option<(u64, u64)>, bbb: Option<(u64, u64)>) -> BTreeMap<String, LiqSymbol> {
    BTreeMap::from([
        (AAA.to_owned(), liq_symbol(AAA, aaa)),
        (BBB.to_owned(), liq_symbol(BBB, bbb)),
    ])
}

fn marks(entries: &[(&str, u64, u64)]) -> MarkSet {
    entries
        .iter()
        .map(|(s, usdt, seq)| {
            (
                (*s).to_owned(),
                RecordedMark {
                    mark: usdt * 10,
                    seq: *seq,
                },
            )
        })
        .collect()
}

/// A position of `lots` (signed) entered at `at` USDT with `margin` USDT.
fn state_of(lots: i64, at: i128, margin: i128, leverage: u32) -> PositionState {
    PositionState {
        size: lots,
        entry_value: i128::from(lots.unsigned_abs()) * at * USDT / 1_000,
        margin: margin * USDT,
        leverage,
        realized_pnl: 0,
    }
}

fn iso(p: &PositionState) -> Isolated {
    super::risk_engine::isolated(p).unwrap()
}

fn member(n: u128) -> (Uuid, MemberId) {
    (Uuid::from_u128(n), MemberId(n))
}

fn tick(usdt: u64, seq: u64) -> PriceTick {
    PriceTick {
        source: WorkingType::Mark,
        price: Ticks(usdt * 10),
        seq,
    }
}

/// The cross member of the replay: a long of 1.5 on AAA (margin 7 500) and a short of 1 on BBB
/// (margin 5 000), both at 50 000, and no `available`.
fn cross_holder() -> CrossHolder {
    CrossHolder {
        member: Uuid::from_u128(3),
        available: 0,
        positions: BTreeMap::from([
            (
                (AAA.to_owned(), PositionSide::Both),
                state_of(1_500, 50_000, 7_500, 10),
            ),
            (
                (BBB.to_owned(), PositionSide::Both),
                state_of(-BTC, 50_000, 5_000, 10),
            ),
        ]),
    }
}

#[test]
fn the_mark_set_is_the_newest_mark_run_of_each_symbol() {
    let s = state(Some((44_000, 7)), None);
    assert_eq!(mark_set(&s), marks(&[(AAA, 44_000, 7)]));
    let s = state(Some((44_000, 7)), Some((49_000, 3)));
    assert_eq!(mark_set(&s), marks(&[(AAA, 44_000, 7), (BBB, 49_000, 3)]));
}

#[test]
fn cross_verdicts_depend_on_the_recorded_mark_set_alone() {
    let holders = [cross_holder()];
    let m = MemberId(3);
    // BBB at 49 000: the short is up 1 000, the account (equity 4 500, MM 575) is safe
    let calm = marks(&[(AAA, 44_000, 10), (BBB, 49_000, 4)]);
    // BBB at 55 000: the short is at 0, the account (equity −1 500) is liquidatable
    let stormy = marks(&[(AAA, 44_000, 10), (BBB, 55_000, 5)]);
    // the service's own newest marks do not enter the verdict: two followers' orders, same set
    let early = state(Some((44_000, 10)), Some((49_000, 4)));
    let late = state(Some((44_000, 10)), Some((60_000, 9)));
    let v = |s: &BTreeMap<String, LiqSymbol>, set: &MarkSet| {
        verdicts(s, AAA, &holders, set).unwrap().both[&m]
    };
    assert_eq!(v(&early, &calm), v(&late, &calm));
    assert_eq!(v(&early, &stormy), v(&late, &stormy));
    assert!(!v(&early, &calm).liquidatable);
    let storm = v(&early, &stormy);
    assert!(
        storm.liquidatable,
        "AAA is the worst leg (equity ≤ 0, first key)"
    );
    assert_eq!(storm.ratio_bps, None);
    // BBB's own verdict under the same set: not its worst leg
    assert!(!verdicts(&early, BBB, &holders, &stormy).unwrap().both[&m].liquidatable);
    // a symbol absent from the set counts at its entry value: MM 250, equity 5 000
    let no_bbb = marks(&[(AAA, 44_000, 10)]);
    let without = v(&early, &no_bbb);
    assert!(!without.liquidatable);
    assert_eq!(without.backing.minor(), 5_000 * USDT);
}

/// Runs two mark ticks of AAA for the one-way `positions`: a full close at the bankruptcy
/// price (ended unfilled), then the market close the second tick sends. Each tick's verdicts are
/// those of `sets[i]`; the liquidations of each tick, with the verdicts.
fn two_ticks(
    sets: [&MarkSet; 2],
    positions: &BTreeMap<MemberId, Isolated>,
    holders: &[CrossHolder],
) -> Vec<(Liquidation, CrossVerdicts)> {
    let s = state(None, None);
    let mut liq = Liquidator::restore(config(), 1, []);
    let mut triggers = TriggerBook::new();
    let mut out = Vec::new();
    for (i, set) in sets.iter().enumerate() {
        let seq = u64::try_from(i).unwrap() + 10;
        let cross = verdicts(&s, AAA, holders, set).unwrap();
        let ls = liq
            .on_mark_with(
                tick(44_000, seq),
                &s[AAA].tiers,
                s[AAA].units,
                positions,
                &cross.both,
                &mut triggers,
            )
            .unwrap();
        for l in ls {
            liq.on_order_ended(l.order_id);
            out.push((
                l,
                CrossVerdicts {
                    both: cross.both.clone(),
                    long: cross.long.clone(),
                    short: cross.short.clone(),
                },
            ));
        }
    }
    out
}

#[test]
fn a_market_close_the_fund_cannot_cover_is_an_adl_of_the_ranked_opposite_side() {
    let s = state(None, None);
    let (bankrupt, b) = member(1);
    let (_, one_way) = member(2);
    let (_, hedger) = member(4);
    // the bankrupt long: 1.5 at 50 000, margin 7 500; at 44 000 its equity is −1 500
    let mut positions = BTreeMap::from([
        (b, iso(&state_of(1_500, 50_000, 7_500, 10))),
        // a one-way short at 20× (score 12 % × 5.17×) and a losing one (not in the queue)
        (one_way, iso(&state_of(-BTC, 50_000, 2_500, 20))),
        (MemberId(5), iso(&state_of(-BTC, 40_000, 8_000, 5))),
    ]);
    // a hedge short at 10× (12 % × 4×): second in line, and a hedge long (same direction: out)
    let hedged = HedgePositions {
        long: BTreeMap::from([(MemberId(6), iso(&state_of(BTC, 40_000, 4_000, 10)))]),
        short: BTreeMap::from([(hedger, iso(&state_of(-BTC, 50_000, 5_000, 10)))]),
    };
    let set = marks(&[(AAA, 44_000, 10)]);
    let ticks = two_ticks([&set, &set], &positions, &[]);
    assert_eq!(ticks.len(), 2);
    let (full, _) = &ticks[0];
    assert_eq!(full.stage, LiquidationStage::Full);
    // a full close at the bankruptcy price never draws on the fund: no ADL, whatever it holds
    let w = decide(
        &s[AAA],
        &set,
        PositionSide::Both,
        full,
        &positions,
        &hedged,
        &CrossVerdicts::default(),
        -1,
    )
    .unwrap();
    assert!(w.adl.is_none());
    let (market, cross) = &ticks[1];
    assert_eq!(market.stage, LiquidationStage::FullMarket);
    assert!(
        matches!(market.close, Command::Place(o) if matches!(o.kind, OrderKind::Market { .. }))
    );
    // (75 000 − 7 500) / 1.5 = 45 000
    assert_eq!(market.bankruptcy_price, Some(Ticks(450_000)));

    // the fund holds the deficit: the market close stays, and draws 1 500 from it
    let w = decide(
        &s[AAA],
        &set,
        PositionSide::Both,
        market,
        &positions,
        &hedged,
        cross,
        1_500 * USDT,
    )
    .unwrap();
    assert!(w.adl.is_none());
    assert_eq!(w.deficit, 1_500 * USDT);

    // the fund holds 500: an ADL of the 20× one-way short (1 000) then the hedge short (500)
    let w = decide(
        &s[AAA],
        &set,
        PositionSide::Both,
        market,
        &positions,
        &hedged,
        cross,
        500 * USDT,
    )
    .unwrap();
    let (execution, record) = w.adl.unwrap();
    assert_eq!(execution.id, format!("adl:{AAA}:11:{bankrupt}:both"));
    assert!(execution.long);
    assert_eq!(execution.ticks, 450_000);
    assert_eq!(
        execution.bankrupt,
        AdlLeg {
            member: bankrupt,
            side: PositionSide::Both,
            lots: 1_500
        }
    );
    assert_eq!(
        execution.reductions,
        vec![
            AdlLeg {
                member: Uuid::from_u128(2),
                side: PositionSide::Both,
                lots: 1_000
            },
            AdlLeg {
                member: Uuid::from_u128(4),
                side: PositionSide::Short,
                lots: 500
            },
        ]
    );
    assert_eq!(record.kind, "adl");
    assert_eq!(record.id, execution.id);
    assert_eq!(record.stage, "fullMarket");
    assert_eq!((record.mark_seq, record.mark), (11, 440_000));
    assert_eq!(record.fund.as_deref(), Some("500000000"));
    assert_eq!(record.deficit.as_deref(), Some("1500000000"));
    assert_eq!(record.order_id, market.order_id.0);
    assert!(!record.cross);
    let scores: Vec<&str> = record.reductions.iter().map(|r| r.score.as_str()).collect();
    assert_eq!(scores, vec!["621168000000", "480000000000"]);

    // a queue of nobody in profit keeps the market close
    positions.remove(&one_way);
    let w = decide(
        &s[AAA],
        &set,
        PositionSide::Both,
        market,
        &positions,
        &HedgePositions::default(),
        cross,
        0,
    )
    .unwrap();
    assert!(w.adl.is_none());
    assert_eq!(w.deficit, 1_500 * USDT);
}

#[test]
fn a_hedge_bankrupt_side_never_deleverages_its_own_opposite_side() {
    let s = state(None, None);
    let (x, xm) = member(7);
    let (_, other) = member(8);
    // X in hedge mode: a bankrupt long (1 at 50 000, margin 5 000, at 44 000 equity −1 000) and
    // a short in profit; the queue is the other member's short alone
    let hedged = HedgePositions {
        long: BTreeMap::from([(xm, iso(&state_of(BTC, 50_000, 5_000, 10)))]),
        short: BTreeMap::from([
            (xm, iso(&state_of(-BTC, 50_000, 2_500, 20))),
            (other, iso(&state_of(-BTC, 50_000, 5_000, 10))),
        ]),
    };
    let set = marks(&[(AAA, 44_000, 10)]);
    let ticks = two_ticks([&set, &set], &hedged.long, &[]);
    let (market, _) = &ticks[1];
    let w = decide(
        &s[AAA],
        &set,
        PositionSide::Long,
        market,
        &BTreeMap::new(),
        &hedged,
        &CrossVerdicts::default(),
        0,
    )
    .unwrap();
    let (execution, record) = w.adl.unwrap();
    assert_eq!(execution.id, format!("adl:{AAA}:11:{x}:long"));
    assert_eq!(execution.bankrupt.side, PositionSide::Long);
    assert_eq!(
        execution.reductions,
        vec![AdlLeg {
            member: Uuid::from_u128(8),
            side: PositionSide::Short,
            lots: 1_000
        }]
    );
    assert_eq!(record.position_side, "long");
}

#[test]
fn a_recorded_cross_adl_replays_from_its_mark_set() {
    // the cross member of `cross_holder` goes bankrupt on AAA when BBB is at 55 000; a one-way
    // short on AAA is the queue
    let holders = [cross_holder()];
    let (c, cm) = member(3);
    let positions = BTreeMap::from([
        (
            cm,
            iso(&holders[0].positions[&(AAA.to_owned(), PositionSide::Both)]),
        ),
        (MemberId(2), iso(&state_of(-2 * BTC, 50_000, 10_000, 10))),
    ]);
    let set1 = marks(&[(AAA, 44_000, 10), (BBB, 55_000, 5)]);
    let set2 = marks(&[(AAA, 44_000, 11), (BBB, 55_000, 5)]);
    let live = two_ticks([&set1, &set2], &positions, &holders);
    assert_eq!(live.len(), 2);
    let (full, _) = &live[0];
    // backing max(0, account −1 500 − leg −1 500) = 0: bankruptcy of its own margin
    assert_eq!(full.bankruptcy_price, Some(Ticks(450_000)));
    let s = state(Some((44_000, 11)), Some((55_000, 5)));
    let (market, cross) = &live[1];
    let w = decide(
        &s[AAA],
        &set2,
        PositionSide::Both,
        market,
        &positions,
        &HedgePositions::default(),
        cross,
        0,
    )
    .unwrap();
    let (execution, record) = w.adl.unwrap();
    assert!(record.cross);
    assert_eq!(record.deficit.as_deref(), Some("1500000000"));
    assert_eq!(execution.bankrupt.member, c);
    assert_eq!(execution.reductions.len(), 1);
    assert_eq!(execution.reductions[0].lots, 1_500);

    // the record as appended to evt.risk_<symbol>.0 (camelCase fields of RSK-54)
    let json = serde_json::to_value(&record).unwrap();
    for field in [
        "id",
        "kind",
        "symbol",
        "markSeq",
        "mark",
        "marks",
        "member",
        "positionSide",
        "stage",
        "cross",
        "orderId",
        "ratioBps",
        "bankruptcyTicks",
        "fund",
        "deficit",
        "reductions",
    ] {
        assert!(json.get(field).is_some(), "{field}: {json}");
    }
    assert_eq!(json["marks"][BBB]["mark"], 550_000);
    assert_eq!(json["reductions"][0]["positionSide"], "both");
    let read: RiskDecision = serde_json::from_value(json).unwrap();
    assert_eq!(read, record);

    // replay: the service now holds other newest marks (BBB at 49 000, where the account is safe),
    // but the verdicts come from the recorded set; the decision is the same
    let moved = state(Some((44_000, 11)), Some((49_000, 6)));
    assert!(
        !verdicts(&moved, AAA, &holders, &mark_set(&moved))
            .unwrap()
            .both[&cm]
            .liquidatable,
        "the follower order would decide otherwise"
    );
    let replayed = two_ticks([&set1, &read.marks], &positions, &holders);
    let (market2, cross2) = &replayed[1];
    let fund: i128 = read.fund.as_deref().unwrap().parse().unwrap();
    let again = decide(
        &moved[AAA],
        &read.marks,
        PositionSide::Both,
        market2,
        &positions,
        &HedgePositions::default(),
        cross2,
        fund,
    )
    .unwrap()
    .adl
    .unwrap();
    assert_eq!(again.0, execution);
    assert_eq!(again.1, record);
}

/// A take-profit closing `position_side` of member 9 (FUT-8, RSK-53).
fn take_profit(
    id: u64,
    side: FutSide,
    stop_usdt: u64,
    position_side: PositionSide,
) -> TriggerOrder {
    TriggerOrder {
        id,
        member: Uuid::from_u128(9),
        side,
        order_type: OrderType::TakeProfit,
        stop_ticks: stop_usdt * 10,
        working_type: FutWorking::Mark,
        lots: None,
        reduce_only: true,
        limit: None,
        parent: None,
        armed: true,
        position_side,
    }
}

#[test]
fn hedge_sides_have_trigger_books_of_their_own() {
    // a TP of each side of one member: one book would refuse the second TP of the group (FUT-8)
    let long_tp = take_profit(1, FutSide::Sell, 51_000, PositionSide::Long);
    let short_tp = take_profit(2, FutSide::Buy, 49_000, PositionSide::Short);
    let mut one = super::risk_service::trigger_books(&[
        TriggerOrder {
            position_side: PositionSide::Both,
            ..long_tp
        },
        TriggerOrder {
            position_side: PositionSide::Both,
            ..short_tp
        },
    ]);
    assert_eq!(one.of(PositionSide::Both).iter().count(), 1);
    let mut books = super::risk_service::trigger_books(&[long_tp, short_tp]);
    assert!(books.of(PositionSide::Both).is_empty());
    assert_eq!(books.of(PositionSide::Long).iter().count(), 1);
    assert_eq!(books.of(PositionSide::Short).iter().count(), 1);

    // each book is evaluated against its side's positions: the long 1 BTC, the short 0.3
    let m = MemberId(9);
    let units = ContractUnits::new(100).unwrap();
    let side_book = |p: oxb_engine_risk::Position| {
        let mut b = oxb_engine_risk::PositionBook::new(units);
        b.restore(m, p);
        b
    };
    let long_pos = iso(&state_of(BTC, 50_000, 5_000, 10)).position;
    let short_pos = iso(&state_of(-300, 50_000, 1_500, 10)).position;
    // 52 000: the long side's TP fires for the long's whole size; the short side's waits
    let fired = books
        .of(PositionSide::Long)
        .on_tick(tick(52_000, 1), &side_book(long_pos));
    let decisions: Vec<_> = fired
        .into_iter()
        .filter_map(super::risk_service::trigger_decision)
        .collect();
    assert_eq!(
        decisions,
        vec![TriggerDecision::Fire { id: 1, lots: 1_000 }]
    );
    assert!(
        books
            .of(PositionSide::Short)
            .on_tick(tick(52_000, 1), &side_book(short_pos))
            .is_empty()
    );
    // 48 000: the short side's TP fires for the short's size, not the long's
    let fired = books
        .of(PositionSide::Short)
        .on_tick(tick(48_000, 2), &side_book(short_pos));
    let decisions: Vec<_> = fired
        .into_iter()
        .filter_map(super::risk_service::trigger_decision)
        .collect();
    assert_eq!(decisions, vec![TriggerDecision::Fire { id: 2, lots: 300 }]);
    // a side gone flat expires its armed TP/SL, the other side's stay
    let mut books = super::risk_service::trigger_books(&[long_tp, short_tp]);
    let gone = books
        .of(PositionSide::Short)
        .on_position(m, &oxb_engine_risk::Position::FLAT);
    let decisions: Vec<_> = gone
        .into_iter()
        .filter_map(super::risk_service::trigger_decision)
        .collect();
    assert_eq!(
        decisions,
        vec![TriggerDecision::Expire {
            id: 2,
            reason: TriggerExpiry::PositionClosed
        }]
    );
    assert_eq!(books.of(PositionSide::Long).iter().count(), 1);
}

/// One mark tick of AAA in `liq`'s symbol, as the service runs it: the episodes ahead of it and
/// each liquidation started (RSK-28).
fn run_tick(
    liq: &mut super::risk_service::Liq,
    positions: &BTreeMap<MemberId, Isolated>,
    seq: u64,
) -> (
    Vec<Liquidation>,
    BTreeMap<(PositionSide, MemberId), oxb_engine_risk::Episode>,
) {
    let s = liq.symbols.get_mut(AAA).unwrap();
    let before = s.episodes();
    let ls = s
        .liquidator
        .on_mark_with(
            tick(44_000, seq),
            &s.tiers,
            s.units,
            positions,
            &BTreeMap::new(),
            &mut TriggerBook::new(),
        )
        .unwrap();
    for l in &ls {
        s.started(PositionSide::Both, l);
    }
    (ls, before)
}

fn liq_state() -> super::risk_service::Liq {
    super::risk_service::Liq {
        symbols: state(None, None),
        ends: BTreeMap::new(),
    }
}

/// RSK-28 (OXB-15.2): an order whose end event the service never saw (a follower restarted past
/// it, or a record with no events) is freed once `evt.perp.<shard>` is read past its close, so
/// the member is liquidated again instead of waiting until a restart.
#[test]
fn a_liquidation_whose_end_was_missed_is_freed_once_its_close_is_read_past() {
    let mut liq = liq_state();
    let (_, m) = member(1);
    let positions = BTreeMap::from([(m, iso(&state_of(1_500, 50_000, 7_500, 10)))]);
    let (full, _) = run_tick(&mut liq, &positions, 10);
    assert_eq!(full[0].stage, LiquidationStage::Full);
    // the close is stored at 7 of cmd.perp.0; the end follower has read through 5
    liq.read_through(0, 5);
    liq.symbols
        .get_mut(AAA)
        .unwrap()
        .appended(full[0].order_id, 7, Some(5));
    assert!(run_tick(&mut liq, &positions, 11).0.is_empty(), "in flight");
    // record 7 carried no end of the order (missed): reading past it frees the member
    liq.read_through(0, 7);
    assert!(liq.symbols[AAA].sent.is_empty());
    let (market, _) = run_tick(&mut liq, &positions, 12);
    assert_eq!(market[0].stage, LiquidationStage::FullMarket);

    // a close whose record was read before its append answered is freed at once
    let s = liq.symbols.get_mut(AAA).unwrap();
    s.appended(market[0].order_id, 9, Some(9));
    assert!(s.sent.is_empty());
    assert_eq!(run_tick(&mut liq, &positions, 13).0.len(), 1);
}

/// RSK-28 (OXB-15.2): a stage none of whose commands were appended goes back to the episode
/// ahead of its tick; one whose close append failed stays in flight and is appended again.
#[test]
fn a_stage_not_sent_is_reverted_and_an_unknown_close_is_sent_again() {
    let mut liq = liq_state();
    let (_, m) = member(1);
    let positions = BTreeMap::from([(m, iso(&state_of(1_500, 50_000, 7_500, 10)))]);
    let (full, before) = run_tick(&mut liq, &positions, 10);
    // the decision record failed: undone, decided again on the next tick
    liq.symbols
        .get_mut(AAA)
        .unwrap()
        .revert(PositionSide::Both, &full[0], &before);
    assert!(liq.symbols[AAA].sent.is_empty());
    assert_eq!(liq.symbols[AAA].episodes().len(), 0);
    let (again, _) = run_tick(&mut liq, &positions, 11);
    assert_eq!(again[0].stage, LiquidationStage::Full);

    // the close append failed (unknown outcome): still in flight, listed to append again
    let s = liq.symbols.get_mut(AAA).unwrap();
    let unsent = s.unsent();
    assert_eq!(unsent.len(), 1);
    assert_eq!(unsent[0].liquidation, again[0]);
    assert!(run_tick(&mut liq, &positions, 12).0.is_empty(), "in flight");
    // appended again (the log answers the earlier sequence for a stored id), then read past
    liq.symbols
        .get_mut(AAA)
        .unwrap()
        .appended(again[0].order_id, 20, None);
    assert!(liq.symbols[AAA].unsent().is_empty());
    liq.read_through(0, 20);
    assert_eq!(
        run_tick(&mut liq, &positions, 13).0[0].stage,
        LiquidationStage::FullMarket
    );
}

/// RSK-28 (OXB-15.3): a close whose append left it unknown is not appended again once its
/// position is flat as stored: its first copy was stored and settled, and a second copy past the
/// log's duplicate window would close a position that is already closed.
#[tokio::test]
async fn an_unknown_close_of_a_closed_position_is_not_appended_again() {
    use oxb_infra_eventlog::{EventLog, Subject, memory::MemoryEventLog};

    let log = MemoryEventLog::new();
    let cmd = Subject::cmd(super::risk_service::PERP_ENGINE, 0).unwrap();
    let mut liq = liq_state();
    let (_, m) = member(1);
    let positions = BTreeMap::from([(m, iso(&state_of(1_500, 50_000, 7_500, 10)))]);
    let (full, _) = run_tick(&mut liq, &positions, 10);
    assert_eq!(
        liq.symbols[AAA].unsent().len(),
        1,
        "the close append failed"
    );
    let state = std::sync::Arc::new(tokio::sync::Mutex::new(liq));

    // still open as stored: the close is appended again, never its CancelAll (OXB-15.5): the
    // cancel was stored before the close, and a copy past the log's duplicate window would cancel
    // the orders the member placed since
    super::risk_service::resend_unsent(
        &log,
        &state,
        AAA,
        (&positions, &HedgePositions::default()),
        &BTreeSet::new(),
    )
    .await
    .unwrap();
    assert_eq!(log.last_seq(&cmd).await.unwrap(), 1, "the close alone");
    let mut reader = log.read(&cmd, 1).await.unwrap();
    let stored = reader.next().await.unwrap().unwrap();
    match oxb_engine_matching::codec::decode_command(&stored.payload, 1).unwrap() {
        oxb_engine_matching::ShardCommand::Book {
            command: oxb_engine_matching::Command::Place(order),
            ..
        } => assert_eq!(order.id, full[0].order_id),
        other => panic!("not the close: {other:?}"),
    }
    assert!(state.lock().await.symbols[AAA].unsent().is_empty());

    // the same close unknown again, its position now flat as stored: ended, nothing appended
    state
        .lock()
        .await
        .symbols
        .get_mut(AAA)
        .unwrap()
        .started(PositionSide::Both, &full[0]);
    super::risk_service::resend_unsent(
        &log,
        &state,
        AAA,
        (&BTreeMap::new(), &HedgePositions::default()),
        &BTreeSet::new(),
    )
    .await
    .unwrap();
    assert_eq!(log.last_seq(&cmd).await.unwrap(), 1);
    assert!(
        state.lock().await.symbols[AAA].sent.is_empty(),
        "the member is freed"
    );

    // unknown again on a position still open as stored, but the projector recorded the order as
    // applied (its first copy was stored): ended, nothing appended (RSK-28)
    state
        .lock()
        .await
        .symbols
        .get_mut(AAA)
        .unwrap()
        .started(PositionSide::Both, &full[0]);
    super::risk_service::resend_unsent(
        &log,
        &state,
        AAA,
        (&positions, &HedgePositions::default()),
        &BTreeSet::from([full[0].order_id.0]),
    )
    .await
    .unwrap();
    assert_eq!(log.last_seq(&cmd).await.unwrap(), 1);
    let liq = state.lock().await;
    assert!(liq.symbols[AAA].sent.is_empty(), "the member is freed");
}

/// RSK-28, RSK-53: a hedge side's stage goes back to that side's episode, the other untouched.
#[test]
fn a_hedge_stage_not_sent_goes_back_on_its_own_side() {
    let mut s = liq_symbol(AAA, None);
    let (_, m) = member(1);
    let hedged = HedgePositions {
        long: BTreeMap::from([(m, iso(&state_of(1_500, 50_000, 7_500, 10)))]),
        short: BTreeMap::from([(m, iso(&state_of(-1_500, 38_000, 7_500, 10)))]),
    };
    let before = s.episodes();
    let ls = s
        .hedge
        .on_mark(
            tick(44_000, 10),
            &s.tiers,
            s.units,
            &hedged,
            &CrossVerdicts::default(),
            &mut super::risk_service_hedge::SideBooks::default(),
        )
        .unwrap();
    assert_eq!(ls.len(), 2);
    for (side, l) in &ls {
        s.started(*side, l);
    }
    let (side, long) = &ls[0];
    assert_eq!(*side, PositionSide::Long);
    s.revert(*side, long, &before);
    let left: Vec<_> = s.episodes().into_keys().collect();
    assert_eq!(left, vec![(PositionSide::Short, m)]);
    assert_eq!(s.sent.len(), 1);
}
