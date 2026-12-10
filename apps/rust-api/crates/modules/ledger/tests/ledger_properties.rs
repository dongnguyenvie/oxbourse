//! LED-51 on Postgres: proptest generates random sequences of deposits, withdrawals, transfers,
//! holds (place, release, capture), trades, fees and reversals, posts each through [`Ledger`] in
//! its own transaction, and after every step asserts against the stored ledger:
//!
//! - LED-3 per entry (every entry ≥ 2 postings, Σ debits = Σ credits per asset);
//! - Σ balances = 0 per asset (credit-normal minus debit-normal);
//! - no member balance < 0 (LED-6);
//! - available = balance − holds: each member `locked` account = Σ its open holds (LED-10);
//! - each cached balance = its postings (LED-5) and = the in-memory model;
//!
//! and at the end that replaying every entry and hold with the same key changes nothing (LED-20).
//!
//! `TEST_DATABASE_URL`; skipped when it is not set. The suite has a database of its own
//! (`isolated_db`), because its checks filter postings by asset and would slow down as a shared
//! append-only ledger grows (ENG-607). Each case uses two fresh assets and fresh members, so cases
//! never see each other's accounts.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use oxb_kernel_core::{SystemClock, codes};
use oxb_kernel_db::Db;
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, Hold, HoldStatus, NewEntry, NewHold, NewPosting, Owner,
    Side, SubBalance, Uuid, WalletType,
};
use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};

const WALLETS: [WalletType; 4] = [
    WalletType::Spot,
    WalletType::Futures,
    WalletType::Binary,
    WalletType::Funding,
];
const MEMBERS: usize = 3;

/// One generated step. Indices are taken modulo what exists when the step runs.
#[derive(Debug, Clone)]
enum Op {
    Deposit {
        m: usize,
        w: usize,
        asset: usize,
        amount: i128,
    },
    Withdraw {
        m: usize,
        w: usize,
        asset: usize,
        amount: i128,
    },
    Transfer {
        m: usize,
        from: usize,
        to: usize,
        asset: usize,
        amount: i128,
    },
    PlaceHold {
        m: usize,
        w: usize,
        asset: usize,
        amount: i128,
    },
    ReleaseHold {
        h: usize,
    },
    /// Capture to the fee account, or to another member's available.
    CaptureHold {
        h: usize,
        to_member: Option<usize>,
    },
    /// Buyer pays `quote` (less `fee` to the fee account) for `base` from the seller, spot.
    Trade {
        buyer: usize,
        seller: usize,
        base: i128,
        quote: i128,
        fee: i128,
    },
    Fee {
        m: usize,
        w: usize,
        asset: usize,
        amount: i128,
    },
    Reverse {
        e: usize,
    },
    /// The same key and payload again: replayed, nothing written.
    Replay {
        e: usize,
    },
    /// The same key with another payload: `IDEMPOTENCY_CONFLICT`.
    Conflict {
        e: usize,
    },
    /// An entry that does not balance: `LEDGER_UNBALANCED`.
    Unbalanced {
        m: usize,
        asset: usize,
        amount: i128,
    },
}

/// A spend: usually well under a deposit, sometimes more (refused by LED-6).
fn amount() -> impl Strategy<Value = i128> {
    prop_oneof![4 => 1i128..1_000, 1 => 1i128..1_000_000, 1 => Just(1i128)]
}

fn deposit() -> impl Strategy<Value = i128> {
    prop_oneof![3 => 1_000i128..100_000, 1 => 1i128..1_000]
}

/// Mostly spot, so spends often meet funds.
fn wallet() -> impl Strategy<Value = usize> + Clone {
    prop_oneof![3 => Just(0usize), 2 => 0..WALLETS.len()]
}

fn op() -> impl Strategy<Value = Op> {
    let m = 0..MEMBERS;
    let w = wallet();
    let a = 0usize..2;
    prop_oneof![
        4 => (m.clone(), w.clone(), a.clone(), deposit())
            .prop_map(|(m, w, asset, amount)| Op::Deposit { m, w, asset, amount }),
        1 => (m.clone(), w.clone(), a.clone(), amount())
            .prop_map(|(m, w, asset, amount)| Op::Withdraw { m, w, asset, amount }),
        3 => (m.clone(), w.clone(), w.clone(), a.clone(), amount()).prop_map(
            |(m, from, to, asset, amount)| Op::Transfer { m, from, to, asset, amount }
        ),
        3 => (m.clone(), w.clone(), a.clone(), amount())
            .prop_map(|(m, w, asset, amount)| Op::PlaceHold { m, w, asset, amount }),
        2 => any::<usize>().prop_map(|h| Op::ReleaseHold { h }),
        2 => (any::<usize>(), prop::option::of(m.clone()))
            .prop_map(|(h, to_member)| Op::CaptureHold { h, to_member }),
        2 => (m.clone(), m.clone(), amount(), amount(), 0i128..50).prop_map(
            |(buyer, seller, base, quote, fee)| Op::Trade { buyer, seller, base, quote, fee }
        ),
        1 => (m.clone(), w.clone(), a.clone(), amount())
            .prop_map(|(m, w, asset, amount)| Op::Fee { m, w, asset, amount }),
        1 => any::<usize>().prop_map(|e| Op::Reverse { e }),
        1 => any::<usize>().prop_map(|e| Op::Replay { e }),
        1 => any::<usize>().prop_map(|e| Op::Conflict { e }),
        1 => (m, a, amount()).prop_map(|(m, asset, amount)| Op::Unbalanced { m, asset, amount }),
    ]
}

/// How a hold closes: back to available, or captured to the fee account (`None`) or to another
/// member's available.
#[derive(Debug, Clone, Copy)]
enum Close {
    Release,
    Capture(Option<usize>),
}

/// One account row of [`World::check`]: id, member, system name, asset, wallet, sub-balance,
/// normal side, cached balance, balance from postings.
type AccountRow = (
    Uuid,
    Option<Uuid>,
    Option<String>,
    Uuid,
    String,
    String,
    String,
    String,
    String,
);

/// The world of one case: its assets, members, book and the model of every balance.
struct World {
    ledger: Ledger,
    db: Db,
    book: Book,
    run: Uuid,
    assets: [Uuid; 2],
    codes: [String; 2],
    members: Vec<Uuid>,
    /// Balance on the normal side, by account key (absent = 0).
    model: HashMap<AccountKey, i128>,
    /// Every posted entry (first post), for replay and reversal.
    posted: Vec<(NewEntry, Uuid)>,
    /// Every placed hold, with the request that placed it.
    holds: Vec<(NewHold, Hold)>,
    seq: u64,
}

fn code() -> String {
    // `[A-Z0-9]{2,12}`: system account names carry it (`hot_wallet:<code>`).
    let n = Uuid::now_v7().as_u128();
    let mut s = String::from("P");
    let mut x = n;
    for _ in 0..10 {
        let d = (x % 36) as u8;
        s.push(char::from(if d < 10 { b'0' + d } else { b'A' + d - 10 }));
        x /= 36;
    }
    s
}

fn err_code(e: &oxb_kernel_core::AppError) -> &'static str {
    e.code()
}

impl World {
    fn new(db: Db, book: Book) -> Self {
        Self {
            ledger: Ledger::new(Arc::new(SystemClock)),
            db,
            book,
            run: Uuid::now_v7(),
            assets: [Uuid::now_v7(), Uuid::now_v7()],
            codes: [code(), code()],
            members: (0..MEMBERS).map(|_| Uuid::now_v7()).collect(),
            model: HashMap::new(),
            posted: Vec::new(),
            holds: Vec::new(),
            seq: 0,
        }
    }

    fn key(&mut self) -> String {
        self.seq += 1;
        format!("prop:{}:{}", self.run, self.seq)
    }

    fn member(&self, m: usize, w: usize, asset: usize, sub: SubBalance) -> AccountKey {
        AccountKey {
            owner: Owner::Member(self.members[m]),
            asset_id: self.assets[asset],
            book: self.book,
            wallet_type: WALLETS[w],
            sub_balance: sub,
        }
    }

    fn system(&self, name: &str, asset: usize) -> AccountKey {
        AccountKey {
            owner: Owner::System(name.to_owned()),
            asset_id: self.assets[asset],
            book: self.book,
            wallet_type: WalletType::Funding,
            sub_balance: SubBalance::Available,
        }
    }

    fn hot(&self, asset: usize) -> AccountKey {
        let name = format!("hot_wallet:{}", self.codes[asset]);
        self.system(&name, asset)
    }

    fn normal(key: &AccountKey) -> Side {
        let chain = matches!(&key.owner, Owner::System(n)
            if n.starts_with("hot_wallet") || n.starts_with("cold_wallet"));
        if chain { Side::Debit } else { Side::Credit }
    }

    /// The model after `legs` (key, side, amount), or `None` when a member account would go
    /// negative (LED-6).
    fn preview(&self, legs: &[(AccountKey, Side, i128)]) -> Option<HashMap<AccountKey, i128>> {
        let mut next = self.model.clone();
        for (k, side, amt) in legs {
            let v = next.entry(k.clone()).or_insert(0);
            *v += if *side == Self::normal(k) {
                *amt
            } else {
                -*amt
            };
        }
        let ok = next
            .iter()
            .all(|(k, v)| !matches!(k.owner, Owner::Member(_)) || *v >= 0);
        ok.then_some(next)
    }

    /// Posts `legs` as one entry and checks the outcome against the model.
    async fn post(&mut self, kind: EntryKind, legs: Vec<(AccountKey, Side, i128)>) {
        let key = self.key();
        let expected = self.preview(&legs);
        let mut tx = self.db.begin().await.unwrap();
        let mut postings = Vec::new();
        for (k, side, amt) in &legs {
            postings.push(NewPosting {
                account_id: self.ledger.account(&mut tx, k).await.unwrap(),
                side: *side,
                amount: Amount::from_minor(*amt),
            });
        }
        let entry = NewEntry {
            idempotency_key: key,
            kind,
            reference: Some(format!("prop:{}", self.run)),
            reverses_entry_id: None,
            postings,
        };
        self.finish(tx, entry, expected).await;
    }

    async fn finish(
        &mut self,
        mut tx: oxb_kernel_db::Tx<'static>,
        entry: NewEntry,
        expected: Option<HashMap<AccountKey, i128>>,
    ) {
        match (self.ledger.post(&mut tx, &entry).await, expected) {
            (Ok(p), Some(next)) => {
                assert!(!p.replayed, "a fresh key is not a replay");
                tx.commit().await.unwrap();
                self.model = next;
                self.posted.push((entry, p.id));
            }
            (Err(e), None) => {
                assert_eq!(err_code(&e), codes::INSUFFICIENT_FUNDS, "{e:?}");
                tx.rollback().await.unwrap();
            }
            (Ok(_), None) => panic!("posted an entry that takes a member below zero"),
            (Err(e), Some(_)) => panic!("refused a valid entry: {e:?}"),
        }
    }

    async fn place_hold(&mut self, m: usize, w: usize, asset: usize, amount: i128) {
        let available = self.member(m, w, asset, SubBalance::Available);
        let locked = self.member(m, w, asset, SubBalance::Locked);
        let expected = self.preview(&[
            (available, Side::Debit, amount),
            (locked, Side::Credit, amount),
        ]);
        let req = NewHold {
            member_id: self.members[m],
            asset_id: self.assets[asset],
            book: self.book,
            wallet_type: WALLETS[w],
            amount: Amount::from_minor(amount),
            idempotency_key: self.key(),
            kind: EntryKind::Trade,
            reference: Some(format!("order:{}", Uuid::now_v7())),
        };
        let mut tx = self.db.begin().await.unwrap();
        match (self.ledger.place_hold(&mut tx, &req).await, expected) {
            (Ok(h), Some(next)) => {
                assert_eq!(h.status, HoldStatus::Open);
                assert_eq!(h.amount.minor(), amount);
                tx.commit().await.unwrap();
                self.model = next;
                self.holds.push((req, h));
            }
            (Err(e), None) => {
                assert_eq!(e.code(), codes::INSUFFICIENT_FUNDS, "{e:?}");
                tx.rollback().await.unwrap();
            }
            (r, exp) => panic!("hold {r:?} against model ok={}", exp.is_some()),
        }
    }

    /// Releases or captures hold `h`; a closed hold is returned unchanged with no entry (LED-11).
    async fn close_hold(&mut self, h: usize, close: Close) {
        if self.holds.is_empty() {
            return;
        }
        let i = h % self.holds.len();
        let (req, hold) = self.holds[i].clone();
        let asset = usize::from(req.asset_id == self.assets[1]);
        let w = WALLETS.iter().position(|x| *x == req.wallet_type).unwrap();
        let m = self
            .members
            .iter()
            .position(|x| *x == req.member_id)
            .unwrap();
        let locked = self.member(m, w, asset, SubBalance::Locked);
        let to_key = match close {
            Close::Release => self.member(m, w, asset, SubBalance::Available),
            Close::Capture(None) => self.system("fees", asset),
            Close::Capture(Some(other)) => self.member(other, 0, asset, SubBalance::Available),
        };
        let amount = hold.amount.minor();
        let open = hold.status == HoldStatus::Open;
        let key = self.key();
        let mut tx = self.db.begin().await.unwrap();
        let entries_before = self.count_entries(&mut tx).await;
        let out = match close {
            Close::Release => self.ledger.release_hold(&mut tx, hold.id, &key).await,
            Close::Capture(_) => {
                let to = self.ledger.account(&mut tx, &to_key).await.unwrap();
                self.ledger
                    .capture_hold(&mut tx, hold.id, to, EntryKind::Trade, &key)
                    .await
            }
        }
        .unwrap()
        .expect("a known hold");
        let entries_after = self.count_entries(&mut tx).await;
        tx.commit().await.unwrap();
        if open {
            let status = match close {
                Close::Release => HoldStatus::Released,
                Close::Capture(_) => HoldStatus::Captured,
            };
            assert_eq!(out.status, status);
            assert!(out.close_entry_id.is_some());
            assert_eq!(entries_after, entries_before + 1);
            self.model = self
                .preview(&[
                    (locked, Side::Debit, amount),
                    (to_key, Side::Credit, amount),
                ])
                .expect("closing a hold never goes negative");
            self.holds[i].1 = out;
        } else {
            assert_eq!(out, hold, "a closed hold is returned as it is");
            assert_eq!(entries_after, entries_before, "and posts nothing");
        }
    }

    async fn count_entries(&self, tx: &mut oxb_kernel_db::Tx<'_>) -> i64 {
        sqlx::query_scalar(
            "SELECT count(DISTINCT p.entry_id) FROM ledger_postings p WHERE p.asset_id = ANY($1)",
        )
        .bind(&self.assets[..])
        .fetch_one(tx.executor())
        .await
        .unwrap()
    }

    async fn step(&mut self, op: &Op) {
        match *op {
            Op::Deposit {
                m,
                w,
                asset,
                amount,
            } => {
                let legs = vec![
                    (self.hot(asset), Side::Debit, amount),
                    (
                        self.member(m, w, asset, SubBalance::Available),
                        Side::Credit,
                        amount,
                    ),
                ];
                self.post(EntryKind::Deposit, legs).await;
            }
            Op::Withdraw {
                m,
                w,
                asset,
                amount,
            } => {
                let legs = vec![
                    (
                        self.member(m, w, asset, SubBalance::Available),
                        Side::Debit,
                        amount,
                    ),
                    (self.hot(asset), Side::Credit, amount),
                ];
                self.post(EntryKind::Withdrawal, legs).await;
            }
            Op::Transfer {
                m,
                from,
                to,
                asset,
                amount,
            } => {
                if from == to {
                    return;
                }
                let legs = vec![
                    (
                        self.member(m, from, asset, SubBalance::Available),
                        Side::Debit,
                        amount,
                    ),
                    (
                        self.member(m, to, asset, SubBalance::Available),
                        Side::Credit,
                        amount,
                    ),
                ];
                self.post(EntryKind::Transfer, legs).await;
            }
            Op::PlaceHold {
                m,
                w,
                asset,
                amount,
            } => self.place_hold(m, w, asset, amount).await,
            Op::ReleaseHold { h } => self.close_hold(h, Close::Release).await,
            Op::CaptureHold { h, to_member } => self.close_hold(h, Close::Capture(to_member)).await,
            Op::Trade {
                buyer,
                seller,
                base,
                quote,
                fee,
            } => {
                if buyer == seller {
                    return;
                }
                let fee = fee.min(quote);
                let mut legs = vec![
                    (
                        self.member(seller, 0, 0, SubBalance::Available),
                        Side::Debit,
                        base,
                    ),
                    (
                        self.member(buyer, 0, 0, SubBalance::Available),
                        Side::Credit,
                        base,
                    ),
                    (
                        self.member(buyer, 0, 1, SubBalance::Available),
                        Side::Debit,
                        quote,
                    ),
                ];
                if quote - fee > 0 {
                    legs.push((
                        self.member(seller, 0, 1, SubBalance::Available),
                        Side::Credit,
                        quote - fee,
                    ));
                }
                if fee > 0 {
                    legs.push((self.system("fees", 1), Side::Credit, fee));
                }
                self.post(EntryKind::Trade, legs).await;
            }
            Op::Fee {
                m,
                w,
                asset,
                amount,
            } => {
                let legs = vec![
                    (
                        self.member(m, w, asset, SubBalance::Available),
                        Side::Debit,
                        amount,
                    ),
                    (self.system("fees", asset), Side::Credit, amount),
                ];
                self.post(EntryKind::Fee, legs).await;
            }
            Op::Reverse { e } => self.reverse(e).await,
            Op::Replay { e } => self.replay(e).await,
            Op::Conflict { e } => self.conflict(e).await,
            Op::Unbalanced { m, asset, amount } => {
                let key = self.key();
                let mut tx = self.db.begin().await.unwrap();
                let hot = self
                    .ledger
                    .account(&mut tx, &self.hot(asset))
                    .await
                    .unwrap();
                let acct = self
                    .ledger
                    .account(&mut tx, &self.member(m, 0, asset, SubBalance::Available))
                    .await
                    .unwrap();
                let entry = NewEntry {
                    idempotency_key: key,
                    kind: EntryKind::Deposit,
                    reference: None,
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: hot,
                            side: Side::Debit,
                            amount: Amount::from_minor(amount + 1),
                        },
                        NewPosting {
                            account_id: acct,
                            side: Side::Credit,
                            amount: Amount::from_minor(amount),
                        },
                    ],
                };
                let e = self.ledger.post(&mut tx, &entry).await.unwrap_err();
                assert_eq!(e.code(), codes::LEDGER_UNBALANCED);
                tx.rollback().await.unwrap();
            }
        }
    }

    /// The key of the account `id` (for the model of a reversal).
    async fn key_of(&self, id: Uuid) -> AccountKey {
        let (user, system, asset, book, wallet, sub): (
            Option<Uuid>,
            Option<String>,
            Uuid,
            String,
            String,
            String,
        ) = sqlx::query_as(
            "SELECT owner_user_id, system_name, asset_id, book::text, wallet_type::text, \
             sub_balance::text FROM ledger_accounts WHERE id = $1",
        )
        .bind(id)
        .fetch_one(self.db.pool())
        .await
        .unwrap();
        AccountKey {
            owner: user.map_or_else(|| Owner::System(system.unwrap()), Owner::Member),
            asset_id: asset,
            book: if book == "paper" {
                Book::Paper
            } else {
                Book::Real
            },
            wallet_type: match wallet.as_str() {
                "spot" => WalletType::Spot,
                "futures" => WalletType::Futures,
                "binary" => WalletType::Binary,
                _ => WalletType::Funding,
            },
            sub_balance: if sub == "locked" {
                SubBalance::Locked
            } else {
                SubBalance::Available
            },
        }
    }

    /// A reversing `adjustment` that cites the original (LED-4). Hold entries are not reversed
    /// (their hold row would no longer match); a reversal may be refused by LED-6.
    async fn reverse(&mut self, e: usize) {
        let candidates: Vec<usize> = (0..self.posted.len())
            .filter(|i| self.posted[*i].0.kind != EntryKind::Adjustment)
            .collect();
        if candidates.is_empty() {
            return;
        }
        let (orig, orig_id) = self.posted[candidates[e % candidates.len()]].clone();
        let mut legs = Vec::new();
        for p in &orig.postings {
            let flipped = if p.side == Side::Debit {
                Side::Credit
            } else {
                Side::Debit
            };
            legs.push((self.key_of(p.account_id).await, flipped, p.amount.minor()));
        }
        let expected = self.preview(&legs);
        let entry = NewEntry {
            idempotency_key: format!("reverse:{orig_id}"),
            kind: EntryKind::Adjustment,
            reference: orig.reference.clone(),
            reverses_entry_id: Some(orig_id),
            postings: orig
                .postings
                .iter()
                .zip(&legs)
                .map(|(p, (_, side, _))| NewPosting {
                    account_id: p.account_id,
                    side: *side,
                    amount: p.amount,
                })
                .collect(),
        };
        // a second reversal of the same entry replays the first (same key, same payload)
        if let Some((_, first)) = self
            .posted
            .iter()
            .find(|(x, _)| x.idempotency_key == entry.idempotency_key)
        {
            let first = *first;
            let mut tx = self.db.begin().await.unwrap();
            let p = self.ledger.post(&mut tx, &entry).await.unwrap();
            tx.commit().await.unwrap();
            assert!(p.replayed);
            assert_eq!(p.id, first);
            return;
        }
        let tx = self.db.begin().await.unwrap();
        self.finish(tx, entry, expected).await;
    }

    async fn replay(&mut self, e: usize) {
        if self.posted.is_empty() {
            return;
        }
        let (entry, id) = self.posted[e % self.posted.len()].clone();
        let mut shuffled = entry.clone();
        shuffled.postings.reverse(); // posting order is not part of the payload
        let mut tx = self.db.begin().await.unwrap();
        let p = self.ledger.post(&mut tx, &shuffled).await.unwrap();
        tx.commit().await.unwrap();
        assert!(p.replayed, "same key and payload is a replay");
        assert_eq!(p.id, id, "and returns the first entry");
    }

    async fn conflict(&mut self, e: usize) {
        if self.posted.is_empty() {
            return;
        }
        let (mut entry, _) = self.posted[e % self.posted.len()].clone();
        entry.reference = Some(format!("other:{}", Uuid::now_v7()));
        let mut tx = self.db.begin().await.unwrap();
        let err = self.ledger.post(&mut tx, &entry).await.unwrap_err();
        tx.rollback().await.unwrap();
        // the payload differs: a conflict, never a second write
        assert_eq!(err.code(), codes::IDEMPOTENCY_CONFLICT, "{err:?}");
    }

    /// Every invariant of LED-51 against the stored ledger.
    async fn check(&self) -> Result<(), TestCaseError> {
        let pool = self.db.pool();
        let assets = &self.assets[..];
        // LED-3 per entry
        let bad: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ( \
               SELECT entry_id FROM ledger_postings WHERE asset_id = ANY($1) GROUP BY entry_id \
               HAVING count(*) < 2) x",
        )
        .bind(assets)
        .fetch_one(pool)
        .await
        .unwrap();
        prop_assert_eq!(bad, 0, "entries with fewer than 2 postings");
        let bad: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ( \
               SELECT entry_id, asset_id FROM ledger_postings WHERE asset_id = ANY($1) \
               GROUP BY entry_id, asset_id \
               HAVING sum(CASE WHEN side = 'debit' THEN amount ELSE -amount END) <> 0) x",
        )
        .bind(assets)
        .fetch_one(pool)
        .await
        .unwrap();
        prop_assert_eq!(bad, 0, "unbalanced entries (LED-3)");

        // balances, cached and from postings, by account
        let rows: Vec<AccountRow> =
            sqlx::query_as(
                "SELECT a.id, a.owner_user_id, a.system_name, a.asset_id, a.wallet_type::text, \
                 a.sub_balance::text, a.normal_side::text, b.balance::text, \
                 COALESCE((SELECT sum(CASE WHEN p.side = a.normal_side THEN p.amount ELSE -p.amount END) \
                   FROM ledger_postings p WHERE p.account_id = a.id), 0)::text \
                 FROM ledger_accounts a JOIN ledger_balances b ON b.account_id = a.id \
                 WHERE a.asset_id = ANY($1)",
            )
            .bind(assets)
            .fetch_all(pool)
            .await
            .unwrap();
        let mut net: BTreeMap<Uuid, i128> = BTreeMap::new();
        let mut stored: HashMap<AccountKey, i128> = HashMap::new();
        for (id, user, system, asset, wallet, sub, normal, cached, from_postings) in rows {
            let cached: i128 = cached.parse().unwrap();
            let from_postings: i128 = from_postings.parse().unwrap();
            prop_assert_eq!(cached, from_postings, "cached balance of {} (LED-5)", id);
            *net.entry(asset).or_insert(0) += if normal == "credit" { cached } else { -cached };
            if user.is_some() {
                prop_assert!(cached >= 0, "member account {} below zero (LED-6)", id);
            }
            let key = AccountKey {
                owner: user.map_or_else(|| Owner::System(system.clone().unwrap()), Owner::Member),
                asset_id: asset,
                book: self.book,
                wallet_type: WALLETS
                    .into_iter()
                    .find(|w| format!("{w:?}").to_lowercase() == wallet)
                    .unwrap(),
                sub_balance: if sub == "locked" {
                    SubBalance::Locked
                } else {
                    SubBalance::Available
                },
            };
            stored.insert(key, cached);
        }
        for (asset, n) in &net {
            prop_assert_eq!(*n, 0, "Σ balances of asset {} (LED-51)", asset);
        }
        for (k, v) in &self.model {
            prop_assert_eq!(stored.get(k).copied().unwrap_or(0), *v, "model of {:?}", k);
        }
        for (k, v) in &stored {
            prop_assert_eq!(
                self.model.get(k).copied().unwrap_or(0),
                *v,
                "stored {:?}",
                k
            );
        }

        // available = balance − holds: each member locked account holds exactly its open holds
        let mismatched: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ledger_accounts a JOIN ledger_balances b ON b.account_id = a.id \
             WHERE a.asset_id = ANY($1) AND a.owner_user_id IS NOT NULL AND a.sub_balance = 'locked' \
             AND b.balance <> COALESCE((SELECT sum(h.amount) FROM ledger_holds h \
               WHERE h.locked_account_id = a.id AND h.status = 'open'), 0)",
        )
        .bind(assets)
        .fetch_one(pool)
        .await
        .unwrap();
        prop_assert_eq!(mismatched, 0, "locked ≠ Σ open holds (LED-10)");
        Ok(())
    }

    /// Replays every entry and hold placement with its key: nothing changes (LED-20).
    async fn replay_all(&self) -> Result<(), TestCaseError> {
        let before = self.snapshot().await;
        for (entry, id) in &self.posted {
            let mut tx = self.db.begin().await.unwrap();
            let p = self.ledger.post(&mut tx, entry).await.unwrap();
            tx.commit().await.unwrap();
            prop_assert!(p.replayed);
            prop_assert_eq!(p.id, *id);
        }
        for (req, hold) in &self.holds {
            let mut tx = self.db.begin().await.unwrap();
            let h = self.ledger.place_hold(&mut tx, req).await.unwrap();
            tx.commit().await.unwrap();
            prop_assert_eq!(h.id, hold.id, "a replayed placement returns the first hold");
            prop_assert_eq!(h.status, hold.status);
        }
        prop_assert_eq!(self.snapshot().await, before, "replay changed the ledger");
        self.check().await
    }

    /// (entries, postings, Σ balances as text, open holds) of the case's assets.
    async fn snapshot(&self) -> (i64, i64, Vec<(Uuid, String, i64)>, i64) {
        let pool = self.db.pool();
        let assets = &self.assets[..];
        let postings: i64 =
            sqlx::query_scalar("SELECT count(*) FROM ledger_postings WHERE asset_id = ANY($1)")
                .bind(assets)
                .fetch_one(pool)
                .await
                .unwrap();
        let entries: i64 = sqlx::query_scalar(
            "SELECT count(DISTINCT entry_id) FROM ledger_postings WHERE asset_id = ANY($1)",
        )
        .bind(assets)
        .fetch_one(pool)
        .await
        .unwrap();
        let balances: Vec<(Uuid, String, i64)> = sqlx::query_as(
            "SELECT b.account_id, b.balance::text, b.version FROM ledger_balances b \
             JOIN ledger_accounts a ON a.id = b.account_id WHERE a.asset_id = ANY($1) \
             ORDER BY b.account_id",
        )
        .bind(assets)
        .fetch_all(pool)
        .await
        .unwrap();
        let open: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ledger_holds h JOIN ledger_accounts a ON a.id = h.locked_account_id \
             WHERE a.asset_id = ANY($1) AND h.status = 'open'",
        )
        .bind(assets)
        .fetch_one(pool)
        .await
        .unwrap();
        (entries, postings, balances, open)
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

fn cases() -> u32 {
    std::env::var("LEDGER_PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(48)
}

/// LED-51: random sequences keep every invariant after every step, and replay changes nothing.
#[test]
fn random_sequences_conserve_and_replay_changes_nothing() {
    let rt = runtime();
    let Some(own) = rt.block_on(oxb_kernel_testkit::isolated_db()) else {
        return;
    };
    let db: Db = (*own).clone();
    let mut runner = TestRunner::new(Config {
        cases: cases(),
        failure_persistence: None,
        ..Config::default()
    });
    let strategy = (
        prop::collection::vec(op(), 1..40),
        prop_oneof![Just(Book::Real), Just(Book::Paper)],
    );
    let outcome = runner.run(&strategy, |(ops, book)| {
        rt.block_on(async {
            let mut w = World::new(db.clone(), book);
            for op in &ops {
                w.step(op).await;
                w.check().await?;
            }
            w.replay_all().await
        })
    });
    rt.block_on(own.drop_database());
    outcome.unwrap();
}
