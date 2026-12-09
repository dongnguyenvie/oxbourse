//! The spot side of the ledger-writer (SPT-7, SPT-11, SPT-27, LED-13, LED-22): the
//! [`SpotDecoder`] over random engine runs, against a model ledger of holds.
//!
//! - every trade entry balances per asset (debits = credits), its fees go to `fees` in the asset
//!   each side receives, and nothing moves for zero;
//! - holds released = filled + cancelled: a hold sized as the gateway sizes it (SPT-11) is never
//!   captured past its amount, and what it held equals what its fills captured plus what its
//!   release returned; every order that leaves the engine is released exactly once, a resting
//!   order never, a duplicate-id reject never (its reference is the resting order's);
//! - across the run the assets add up: held = credited to members + fees + released + still held.
//!
//! No database: the model applies the ops as `LedgerWriter` would.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

#[path = "../../engines/matching/tests/common/mod.rs"]
mod common;

use std::collections::{BTreeMap, HashMap};

use common::{Gen, live_ids};
use oxb_engine_matching::codec::encode_batch;
use oxb_engine_matching::{
    Asset, Command, Event, EventBatch, Lots, MarketAmount, Matcher, MemberId, NewOrder, OrderId,
    OrderKind, Outcome, RejectReason, Seq, Side, Symbol, SymbolSpec, Ticks, TimeInForce,
};
use oxb_mod_ledger::app::{EngineAccount, EngineOp, EventDecoder};
use oxb_mod_ledger::port::{Owner, Side as Posting, SubBalance};
use oxb_mod_spot::app::matching_service::ledger::{
    FEES_ACCOUNT, SpotDecoder, hold_reference, trade_entry,
};

/// One open hold of the model: asset and what is left.
#[derive(Debug, Clone, Copy)]
struct Hold {
    asset: Asset,
    held: u128,
    left: u128,
}

#[derive(Default)]
struct Model {
    holds: HashMap<String, Hold>,
    released: HashMap<String, u128>,
    captured: HashMap<String, u128>,
    /// Credits per (owner, asset).
    credits: BTreeMap<(String, &'static str), u128>,
    total_held: [u128; 2],
    total_released: [u128; 2],
}

fn ai(a: Asset) -> usize {
    match a {
        Asset::Base => 0,
        Asset::Quote => 1,
    }
}

fn aname(a: Asset) -> &'static str {
    match a {
        Asset::Base => "base",
        Asset::Quote => "quote",
    }
}

fn owner_key(o: &Owner) -> String {
    match o {
        Owner::Member(id) => format!("member:{id}"),
        Owner::System(name) => format!("system:{name}"),
        #[allow(unreachable_patterns)]
        other => format!("{other:?}"),
    }
}

impl Model {
    fn open(&mut self, id: OrderId, asset: Asset, amount: u128) {
        let r = hold_reference(id);
        assert!(!self.holds.contains_key(&r), "one hold per order");
        self.holds.insert(
            r,
            Hold {
                asset,
                held: amount,
                left: amount,
            },
        );
        self.total_held[ai(asset)] += amount;
    }

    fn asset_of(&self, hold: &str) -> Asset {
        self.holds
            .get(hold)
            .unwrap_or_else(|| panic!("no open hold {hold}"))
            .asset
    }

    fn apply(&mut self, ops: &[EngineOp]) {
        for op in ops {
            match op {
                EngineOp::Post(entry) => {
                    let mut debit = [0u128; 2];
                    let mut credit = [0u128; 2];
                    for p in &entry.postings {
                        let minor = u128::try_from(p.amount.minor()).unwrap();
                        assert!(minor > 0, "no zero posting");
                        match (&p.account, p.side) {
                            (EngineAccount::Hold(r), Posting::Debit) => {
                                let h = self
                                    .holds
                                    .get_mut(r)
                                    .unwrap_or_else(|| panic!("capture of a closed hold {r}"));
                                assert!(
                                    minor <= h.left,
                                    "capture {minor} past what {r} has left ({})",
                                    h.left
                                );
                                h.left -= minor;
                                *self.captured.entry(r.clone()).or_default() += minor;
                                debit[ai(h.asset)] += minor;
                            }
                            (
                                EngineAccount::BesideHold {
                                    hold,
                                    owner,
                                    sub_balance,
                                },
                                Posting::Credit,
                            ) => {
                                assert_eq!(*sub_balance, SubBalance::Available);
                                let a = self.asset_of(hold);
                                credit[ai(a)] += minor;
                                *self
                                    .credits
                                    .entry((owner_key(owner), aname(a)))
                                    .or_default() += minor;
                            }
                            other => panic!("unexpected posting {other:?}"),
                        }
                    }
                    assert_eq!(debit, credit, "a trade entry balances per asset");
                }
                EngineOp::Release(r) => {
                    let h = self
                        .holds
                        .remove(r)
                        .unwrap_or_else(|| panic!("release of {r} twice or never held"));
                    *self.released.entry(r.clone()).or_default() += h.left;
                    self.total_released[ai(h.asset)] += h.left;
                    assert_eq!(
                        self.captured.get(r).copied().unwrap_or(0) + h.left,
                        h.held,
                        "held = captured + released for {r}"
                    );
                }
            }
        }
    }
}

/// The gateway's form of a generated order (SPT-11): a market buy by quantity goes as a limit IOC
/// at a cap, a market sell by quote amount does not exist; plus the hold it takes.
fn as_gateway(o: NewOrder, spec: &SymbolSpec, cap: u64) -> (NewOrder, Asset, u128) {
    match o.kind {
        OrderKind::Limit { price, size, .. } => match o.side {
            Side::Buy => (o, Asset::Quote, spec.quote_amount(price, size).unwrap()),
            Side::Sell => (o, Asset::Base, spec.base_amount(size).unwrap()),
        },
        OrderKind::Market {
            amount: MarketAmount::Base(size),
        } => match o.side {
            Side::Buy => {
                let kind = OrderKind::Limit {
                    price: Ticks(cap),
                    size,
                    tif: TimeInForce::Ioc,
                };
                (
                    NewOrder { kind, ..o },
                    Asset::Quote,
                    spec.quote_amount(Ticks(cap), size).unwrap(),
                )
            }
            Side::Sell => (o, Asset::Base, spec.base_amount(size).unwrap()),
        },
        OrderKind::Market {
            amount: MarketAmount::Quote(q),
        } => match o.side {
            Side::Buy => (o, Asset::Quote, q),
            Side::Sell => {
                let size = Lots(u64::try_from(q / 1_000).unwrap().max(1));
                let kind = OrderKind::Market {
                    amount: MarketAmount::Base(size),
                };
                (
                    NewOrder { kind, ..o },
                    Asset::Base,
                    spec.base_amount(size).unwrap(),
                )
            }
        },
    }
}

fn decode(seq: u64, events: Vec<Event>) -> Vec<EngineOp> {
    let batch = EventBatch {
        seq,
        symbol: Some(Symbol::new("BTCUSDT").unwrap()),
        outcome: Outcome::Events(events),
    };
    SpotDecoder.ops(&encode_batch(&batch).unwrap()).unwrap()
}

fn run(seed: u64, spec: SymbolSpec, steps: u64) {
    let mut g = Gen::new(seed);
    let mut m = Matcher::new(spec).unwrap();
    let mut model = Model::default();
    let mut releases: HashMap<OrderId, usize> = HashMap::new();
    for seq in 1..=steps {
        let live = live_ids(m.book());
        let cmd = match g.command(&live) {
            Command::Place(o) => {
                let o = NewOrder { seq: Seq(seq), ..o };
                if m.book().get(o.id).is_some() {
                    // a duplicate id: the gateway's hold would be the resting order's; no new one
                    Command::Place(o)
                } else {
                    let (o, asset, amount) = as_gateway(o, &spec, g.mid + g.band);
                    if amount > 0 {
                        model.open(o.id, asset, amount);
                    }
                    Command::Place(o)
                }
            }
            other => other,
        };
        let mut out = Vec::new();
        m.execute(&cmd, &mut out);
        // zero-size orders hold nothing (the gateway refuses them before a hold); their reject
        // releases a hold that is not there: the writer's no-op
        let ops: Vec<EngineOp> = decode(seq, out.clone())
            .into_iter()
            .filter(|op| !matches!(op, EngineOp::Release(r) if !model.holds.contains_key(r) && out.iter().any(|e| matches!(e, Event::OrderRejected { reason: RejectReason::ZeroSize, .. }))))
            .collect();
        for e in &out {
            match e {
                Event::OrderRejected {
                    id,
                    reason: RejectReason::DuplicateOrder,
                    ..
                } => {
                    assert!(
                        !ops.contains(&EngineOp::Release(hold_reference(*id))),
                        "seed {seed} seq {seq}: a duplicate reject must not release the resting order's hold"
                    );
                }
                Event::OrderCancelled { id, .. }
                | Event::OrderDone { id, .. }
                | Event::OrderRejected { id, .. } => {
                    *releases.entry(*id).or_default() += 1;
                }
                _ => {}
            }
        }
        model.apply(&ops);
        // resting orders still hold; their holds are open
        for o in m.book().orders() {
            assert!(
                model.holds.contains_key(&hold_reference(o.id)),
                "seed {seed} seq {seq}: resting {:?} lost its hold",
                o.id
            );
        }
    }
    for id in releases.keys() {
        assert!(
            m.book().get(*id).is_none(),
            "seed {seed}: {id:?} released while resting"
        );
    }
    // the books balance: held = credited + released + still held
    for a in [Asset::Base, Asset::Quote] {
        let credited: u128 = model
            .credits
            .iter()
            .filter(|((_, n), _)| *n == aname(a))
            .map(|(_, v)| *v)
            .sum();
        let still: u128 = model
            .holds
            .values()
            .filter(|h| h.asset == a)
            .map(|h| h.left)
            .sum();
        assert_eq!(
            model.total_held[ai(a)],
            credited + model.total_released[ai(a)] + still,
            "seed {seed}: {} adds up",
            aname(a)
        );
    }
    assert!(
        model
            .credits
            .keys()
            .any(|(o, _)| o == &format!("system:{FEES_ACCOUNT}"))
            || spec.maker_fee_bps + spec.taker_fee_bps == 0
    );
}

#[test]
fn holds_released_equal_filled_plus_cancelled_over_random_runs() {
    let mut fees = SymbolSpec::new(1_000, 3);
    fees.maker_fee_bps = 7;
    fees.taker_fee_bps = 25;
    for seed in 0..12 {
        let spec = if seed % 2 == 0 {
            SymbolSpec::new(1, 1)
        } else {
            fees
        };
        run(0xBEEF + seed, spec, 3_000);
    }
}

#[test]
fn trade_entry_balances_and_pays_fees_in_the_received_asset() {
    let spec = SymbolSpec::new(100, 2);
    let mut m = Matcher::new(spec).unwrap();
    let (a, b) = (MemberId(0xA), MemberId(0xB));
    let mut out = Vec::new();
    m.execute(
        &Command::Place(NewOrder {
            id: OrderId(1),
            member: a,
            side: Side::Sell,
            kind: OrderKind::Limit {
                price: Ticks(50),
                size: Lots(3),
                tif: TimeInForce::Gtc,
            },
            seq: Seq(1),
        }),
        &mut out,
    );
    out.clear();
    m.execute(
        &Command::Place(NewOrder {
            id: OrderId(2),
            member: b,
            side: Side::Buy,
            kind: OrderKind::Limit {
                price: Ticks(60),
                size: Lots(2),
                tif: TimeInForce::Gtc,
            },
            seq: Seq(2),
        }),
        &mut out,
    );
    let Event::Trade(t) = out[1] else {
        panic!("{out:?}")
    };
    assert_eq!(
        (t.price, t.size, t.base, t.quote),
        (Ticks(50), Lots(2), 200, 200)
    );
    let e = trade_entry(&t).unwrap();
    assert_eq!(e.reference.as_deref(), Some("spot:trade:2:1"));
    let sell = hold_reference(OrderId(1));
    let buy = hold_reference(OrderId(2));
    let posts: Vec<(String, Posting, i128)> = e
        .postings
        .iter()
        .map(|p| {
            let acc = match &p.account {
                EngineAccount::Hold(r) => format!("hold:{r}"),
                EngineAccount::BesideHold { hold, owner, .. } => {
                    format!("{}@{hold}", owner_key(owner))
                }
                other => format!("{other:?}"),
            };
            (acc, p.side, p.amount.minor())
        })
        .collect();
    let mem = |id: u128| owner_key(&Owner::Member(uuid::Uuid::from_u128(id)));
    let fees = owner_key(&Owner::System(FEES_ACCOUNT.to_owned()));
    // fees 0.10 %, rounded up: the seller (maker) gets 200 quote − 1, the buyer (taker) 200 base − 1
    assert_eq!(
        posts,
        vec![
            (format!("hold:{buy}"), Posting::Debit, 200),
            (format!("{}@{buy}", mem(0xA)), Posting::Credit, 199),
            (format!("{fees}@{buy}"), Posting::Credit, 1),
            (format!("hold:{sell}"), Posting::Debit, 200),
            (format!("{}@{sell}", mem(0xB)), Posting::Credit, 199),
            (format!("{fees}@{sell}"), Posting::Credit, 1),
        ]
    );
}

#[test]
fn decoder_moves_nothing_for_outcomes_without_a_book() {
    for outcome in [
        Outcome::AlreadyOpen,
        Outcome::UnknownSymbol,
        Outcome::Malformed,
        Outcome::Opened(SymbolSpec::new(1, 1)),
    ] {
        let batch = EventBatch {
            seq: 1,
            symbol: None,
            outcome,
        };
        assert!(
            SpotDecoder
                .ops(&encode_batch(&batch).unwrap())
                .unwrap()
                .is_empty()
        );
    }
    assert!(
        SpotDecoder.ops(b"not an event record").is_err(),
        "an undecodable record stops the writer"
    );
}
