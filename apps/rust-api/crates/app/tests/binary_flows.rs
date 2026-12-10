//! Flow tests of OXB-5 (BIN-17) on Postgres: `placeBinaryOrder`, the round scheduler and settlement
//! of `oxb_mod_binary` on its real repositories and the real ledger (`BinaryLedgerAdapter`), with a
//! fixed clock and the index log of a recorded file (`fixtures/binary_index_btcusdt.jsonl`) on the
//! memory event log, read through the real `IndexLogTicks` adapter.
//!
//! Needs `TEST_DATABASE_URL` (a Postgres migrated by `oxb_bin_cli migrate up`); skipped when unset.
//! Every test makes its own symbols (a unique code and index symbol) and members, and the tests of
//! this file run one at a time: `binary.advance-rounds` moves the rounds of every symbol, so two
//! tests at once would settle each other's rounds. The times are within the next hours, so the
//! ledger's monthly partitions exist (LED-40).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, Duration, TimeZone, Utc};
use oxb_app::Runtime;
use oxb_app::adapters::{BinaryLedgerAdapter, IndexLogTicks, LedgerAdmin};
use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_infra_index::eventlog::EventLogIndex;
use oxb_infra_index::{IndexLog, IndexTick as LogTick, normalize_symbol};
use oxb_infra_realtime::StreamSender;
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::{AppError, FixedClock, codes};
use oxb_kernel_db::{Conn, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_binary::app::{AdminMeta, PlaceBinaryOrder, SymbolEdit, UseCases};
use oxb_mod_binary::domain::orders::Side;
use oxb_mod_binary::infra::{
    PgAdminRepository, PgOrderRepository, PgRoundRepository, PgSettlementRepository,
    PgViewRepository,
};
use oxb_mod_binary::ledger_port::{
    AccountKey, Amount, AssetRef, Book, EntryKind, NewEntry, NewPosting, Owner, Side as LedgerSide,
    SubBalance, Uuid, WalletType,
};
use oxb_mod_binary::{BinaryLedger, Payout, StakeEntry};
use oxb_mod_ledger::{Ledger, LedgerModule};

/// The recorded index file: `BTCUSDT` ticks from [`FILE_BASE_MS`], a 300 s boundary.
const INDEX_FILE: &str = include_str!("fixtures/binary_index_btcusdt.jsonl");
const FILE_BASE_MS: i64 = 1_765_200_000_000;

/// The payout rate of the test symbols: not a round number, so the floor of EXC-11 shows.
const RATE: &str = "0.8333";
const RATE_10K: i128 = 8_333;

/// What a member is funded with, per book.
const FUNDS: i128 = 10_000_000_000;

/// One test at a time (see the module doc).
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// ---- harness --------------------------------------------------------------------------------

/// Fails `post_payout` once for each order id in `fail`: a crash between two orders (BIN-13).
struct FaultyLedger {
    inner: BinaryLedgerAdapter,
    fail: Mutex<HashSet<String>>,
}

#[async_trait]
impl BinaryLedger for FaultyLedger {
    async fn asset(&self, conn: Conn<'_>) -> Result<AssetRef, AppError> {
        self.inner.asset(conn).await
    }
    async fn post_stake(&self, tx: &mut Tx<'_>, entry: &StakeEntry) -> Result<(), AppError> {
        self.inner.post_stake(tx, entry).await
    }
    async fn asset_id(&self, conn: Conn<'_>, code: &str) -> Result<Option<Uuid>, AppError> {
        self.inner.asset_id(conn, code).await
    }
    async fn post_payout(&self, tx: &mut Tx<'_>, payout: &Payout) -> Result<(), AppError> {
        // the entry is written, then the process "dies" before the commit
        self.inner.post_payout(tx, payout).await?;
        if self.fail.lock().unwrap().remove(&payout.reference) {
            return Err(AppError::internal("injected crash"));
        }
        Ok(())
    }
}

/// Keeps every public stream frame, as `(stream, data)`.
#[derive(Default)]
struct Frames(Mutex<Vec<(String, serde_json::Value)>>);

#[async_trait]
impl StreamSender for Frames {
    async fn send_to_stream(
        &self,
        stream: &str,
        data: &serde_json::Value,
    ) -> oxb_infra_realtime::Result<()> {
        self.0
            .lock()
            .unwrap()
            .push((stream.to_owned(), data.clone()));
        Ok(())
    }
}

struct H {
    deps: Deps,
    clock: Arc<FixedClock>,
    ledger: Arc<Ledger>,
    faults: Arc<FaultyLedger>,
    usdt: Uuid,
    /// The test's index symbol, e.g. `X1A2B3C4D-USDT` (BIN-1).
    index_symbol: String,
    /// `T`: the first tick of the recorded file shifted to now (a 300 s boundary, an hour ahead).
    t0: DateTime<Utc>,
}

async fn harness() -> Option<H> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter("warn")
        .try_init();
    let cfg = Config::from_vars(&Vars::from_pairs([
        ("DATABASE_URL", url.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ]))
    .unwrap();
    let rt = Runtime::build(cfg).await.unwrap();
    let now_ms = Utc::now().timestamp_millis();
    let t0_ms = now_ms.div_euclid(300_000) * 300_000 + 3_600_000;
    let t0 = Utc.timestamp_millis_opt(t0_ms).unwrap();
    let clock = Arc::new(FixedClock::new(t0));
    let mut deps = rt.deps.clone();
    deps.clock = clock.clone();
    let ledger = LedgerModule::new(&deps, Arc::new(LedgerAdmin::new(&deps))).ledger();
    let faults = Arc::new(FaultyLedger {
        inner: BinaryLedgerAdapter::new(&deps),
        fail: Mutex::new(HashSet::new()),
    });
    let usdt = oxb_app::adapters::LedgerAssets::new(&deps)
        .enabled("USDT")
        .await
        .unwrap()
        .expect("USDT in the registry")
        .id;
    let tag = &Uuid::now_v7().simple().to_string()[24..];
    Some(H {
        deps,
        clock,
        ledger,
        faults,
        usdt,
        index_symbol: format!("X{}-USDT", tag.to_ascii_uppercase()),
        t0,
    })
}

macro_rules! harness {
    () => {
        match harness().await {
            Some(h) => h,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate up`)");
                return;
            }
        }
    };
}

/// The recorded file as the index log of `symbol` (a fresh memory event log), shifted so that
/// its first boundary is `t0`.
async fn index_log(symbol: &str, t0: DateTime<Utc>) -> Arc<EventLogIndex> {
    let log = Arc::new(EventLogIndex::new(Arc::new(MemoryEventLog::new())));
    let sym = normalize_symbol(symbol);
    let shift = t0.timestamp_millis() - FILE_BASE_MS;
    for line in INDEX_FILE.lines().filter(|l| !l.trim().is_empty()) {
        let mut tick: LogTick = serde_json::from_str(line).unwrap();
        tick.at_ms += shift;
        tick.symbol = sym.clone();
        tick.id = LogTick::event_id(&sym, tick.at_ms);
        log.append(&tick).await.unwrap();
    }
    log
}

/// An index log of `symbol` with ticks `(offset ms from t0, price)`.
async fn index_from(
    symbol: &str,
    t0: DateTime<Utc>,
    ticks: &[(i64, String)],
) -> Arc<EventLogIndex> {
    let log = Arc::new(EventLogIndex::new(Arc::new(MemoryEventLog::new())));
    let sym = normalize_symbol(symbol);
    for (off, price) in ticks {
        let at_ms = t0.timestamp_millis() + off;
        let tick = LogTick {
            id: LogTick::event_id(&sym, at_ms),
            symbol: sym.clone(),
            at_ms,
            price: price.parse().unwrap(),
            degraded: false,
            sources: vec![],
        };
        log.append(&tick).await.unwrap();
    }
    log
}

impl H {
    /// The use cases on the real repositories, `index` and the (fault-injecting) real ledger.
    fn cases(&self, index: Arc<EventLogIndex>) -> UseCases {
        self.cases_on(index, self.deps.hub.clone())
    }

    fn cases_on(&self, index: Arc<EventLogIndex>, streams: Arc<dyn StreamSender>) -> UseCases {
        let d = &self.deps;
        UseCases::new(
            d.db.clone(),
            self.clock.clone(),
            d.guards.clone(),
            Arc::new(PgRoundRepository),
            Arc::new(PgOrderRepository),
            self.faults.clone(),
            Arc::new(IndexLogTicks::new(index)),
            Arc::new(PgSettlementRepository),
            Arc::new(PgViewRepository),
            d.realtime.clone(),
            streams,
            Arc::new(PgAdminRepository),
            d.audit.clone(),
        )
    }

    fn at(&self, secs: i64) -> DateTime<Utc> {
        self.t0 + Duration::milliseconds(secs * 1000)
    }

    async fn run_at(&self, cases: &UseCases, secs: i64) {
        self.clock.set(self.at(secs));
        cases.run_advance_rounds().await.unwrap();
    }

    /// A 1-minute symbol on the test's index symbol at [`RATE`]; returns (id, code).
    async fn symbol(&self, min: i128, max: i128, exposure: i128, enabled: bool) -> (Uuid, String) {
        let id = Uuid::now_v7();
        let code = format!(
            "T{}-USDT-1M",
            id.simple().to_string()[21..].to_ascii_uppercase()
        );
        sqlx::query(
            "INSERT INTO binary_symbols (id, code, index_symbol, round_seconds, payout_rate, \
             min_stake, max_stake, max_exposure, enabled) \
             VALUES ($1, $2, $3, 60, $4::numeric, $5::numeric, $6::numeric, $7::numeric, $8)",
        )
        .bind(id)
        .bind(&code)
        .bind(&self.index_symbol)
        .bind(RATE)
        .bind(min.to_string())
        .bind(max.to_string())
        .bind(exposure.to_string())
        .bind(enabled)
        .execute(self.deps.db.pool())
        .await
        .unwrap();
        (id, code)
    }

    async fn set_enabled(&self, symbol: Uuid, enabled: bool) {
        sqlx::query("UPDATE binary_symbols SET enabled = $2 WHERE id = $1")
            .bind(symbol)
            .bind(enabled)
            .execute(self.deps.db.pool())
            .await
            .unwrap();
    }

    fn key(&self, owner: Owner, book: Book) -> AccountKey {
        AccountKey {
            owner,
            asset_id: self.usdt,
            book,
            wallet_type: WalletType::Binary,
            sub_balance: SubBalance::Available,
        }
    }

    /// A new member with [`FUNDS`] in the `binary` wallet of both books.
    async fn member(&self) -> Uuid {
        let m = Uuid::now_v7();
        for book in [Book::Real, Book::Paper] {
            let mut tx = self.deps.db.begin().await.unwrap();
            let from = self
                .ledger
                .account(
                    &mut tx,
                    &self.key(Owner::System("test_funding".into()), book),
                )
                .await
                .unwrap();
            let to = self
                .ledger
                .account(&mut tx, &self.key(Owner::Member(m), book))
                .await
                .unwrap();
            self.ledger
                .post(
                    &mut tx,
                    &NewEntry {
                        idempotency_key: format!("test:fund:{m}"),
                        kind: EntryKind::Deposit,
                        reference: None,
                        reverses_entry_id: None,
                        postings: vec![
                            NewPosting {
                                account_id: from,
                                side: LedgerSide::Debit,
                                amount: Amount::from_minor(FUNDS),
                            },
                            NewPosting {
                                account_id: to,
                                side: LedgerSide::Credit,
                                amount: Amount::from_minor(FUNDS),
                            },
                        ],
                    },
                )
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
        m
    }

    /// The member's `binary` `available` balance in `book`.
    async fn balance(&self, member: Uuid, book: Book) -> i128 {
        let v: Option<String> = sqlx::query_scalar(
            "SELECT b.balance::text FROM ledger_balances b \
             JOIN ledger_accounts a ON a.id = b.account_id \
             WHERE a.owner_user_id = $1 AND a.asset_id = $2 AND a.book = $3::text \
             AND a.wallet_type = 'binary' AND a.sub_balance = 'available'",
        )
        .bind(member)
        .bind(self.usdt)
        .bind(book_str(book))
        .fetch_optional(self.deps.db.pool())
        .await
        .unwrap();
        v.map_or(0, |s| s.parse().unwrap())
    }

    /// Σ of every `binary` wallet balance of USDT in `book`: every member and the `binary_pool`
    /// (both credit-normal). A binary entry moves money between these accounts only, so a round
    /// never changes it (BIN-17).
    async fn pool_plus_members(&self, book: Book) -> i128 {
        let v: Option<String> = sqlx::query_scalar(
            "SELECT SUM(b.balance)::text FROM ledger_balances b \
             JOIN ledger_accounts a ON a.id = b.account_id \
             WHERE a.asset_id = $1 AND a.book = $2::text AND a.wallet_type = 'binary' \
             AND (a.owner_user_id IS NOT NULL OR a.system_name = 'binary_pool')",
        )
        .bind(self.usdt)
        .bind(book_str(book))
        .fetch_one(self.deps.db.pool())
        .await
        .unwrap();
        v.map_or(0, |s| s.parse().unwrap())
    }

    async fn pool(&self, book: Book) -> i128 {
        let v: Option<String> = sqlx::query_scalar(
            "SELECT b.balance::text FROM ledger_balances b \
             JOIN ledger_accounts a ON a.id = b.account_id \
             WHERE a.system_name = 'binary_pool' AND a.asset_id = $1 AND a.book = $2::text \
             AND a.wallet_type = 'binary' AND a.sub_balance = 'available'",
        )
        .bind(self.usdt)
        .bind(book_str(book))
        .fetch_optional(self.deps.db.pool())
        .await
        .unwrap();
        v.map_or(0, |s| s.parse().unwrap())
    }

    /// What the `binary_pool` gained from the entries of `orders` (stakes in, payouts out).
    async fn pool_delta_of(&self, orders: &[Uuid]) -> i128 {
        let refs: Vec<String> = orders.iter().map(ToString::to_string).collect();
        let v: Option<String> = sqlx::query_scalar(
            "SELECT SUM(CASE WHEN p.side = a.normal_side THEN p.amount ELSE -p.amount END)::text \
             FROM ledger_postings p JOIN ledger_entries e ON e.id = p.entry_id \
             JOIN ledger_accounts a ON a.id = p.account_id \
             WHERE a.system_name = 'binary_pool' AND e.reference = ANY($1)",
        )
        .bind(&refs)
        .fetch_one(self.deps.db.pool())
        .await
        .unwrap();
        v.map_or(0, |s| s.parse().unwrap())
    }

    /// The round of `symbol` opening at `t0 + secs`.
    async fn round(&self, symbol: Uuid, secs: i64) -> Uuid {
        sqlx::query_scalar("SELECT id FROM binary_rounds WHERE symbol_id = $1 AND opens_at = $2")
            .bind(symbol)
            .bind(self.at(secs))
            .fetch_one(self.deps.db.pool())
            .await
            .unwrap()
    }

    async fn round_row(&self, id: Uuid) -> RoundRow {
        sqlx::query_as(
            "SELECT status::text, trim_scale(open_price)::text, open_tick_id, trim_scale(close_price)::text, \
             close_tick_id, up_stake::text, down_stake::text, up_potential::text, \
             down_potential::text FROM binary_rounds WHERE id = $1",
        )
        .bind(id)
        .fetch_one(self.deps.db.pool())
        .await
        .unwrap()
    }

    async fn order_row(&self, id: Uuid) -> (String, Option<String>) {
        sqlx::query_as("SELECT status::text, payout::text FROM binary_orders WHERE id = $1")
            .bind(id)
            .fetch_one(self.deps.db.pool())
            .await
            .unwrap()
    }

    /// The `binary_payout` entries of an order (key `binary:<roundId>:<orderId>`, LED-20).
    async fn payout_entries(&self, round: Uuid, order: Uuid) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM ledger_entries WHERE idempotency_key = $1 AND kind = 'binary_payout'",
        )
        .bind(format!("binary:{round}:{order}"))
        .fetch_one(self.deps.db.pool())
        .await
        .unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    async fn place(
        &self,
        cases: &UseCases,
        member: Uuid,
        code: &str,
        round: Uuid,
        side: Side,
        stake: i128,
        book: Book,
    ) -> Result<Uuid, AppError> {
        cases
            .place_binary_order(PlaceBinaryOrder {
                member_id: member,
                symbol: code.to_owned(),
                round_id: round,
                side,
                stake,
                book,
                idempotency_key: format!("k-{}", Uuid::now_v7()),
            })
            .await
            .map(|p| p.order.id)
    }
}

/// `(status, open, open tick, close, close tick, up stake, down stake, up potential, down potential)`
type RoundRow = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    String,
    String,
    String,
);

fn book_str(b: Book) -> &'static str {
    match b {
        Book::Real => "real",
        Book::Paper => "paper",
    }
}

/// `stake + floor(stake × RATE)` (BIN-12, EXC-11).
fn won(stake: i128) -> i128 {
    stake + stake * RATE_10K / 10_000
}

// ---- the recorded scenario ------------------------------------------------------------------

/// One order of the scenario: (round index k: opens at t0 + 60k, member index, side, stake, book).
const ORDERS: &[(i64, usize, Side, i128, Book)] = &[
    // R0: 64000.10 → 64010.00, UP wins
    (0, 0, Side::Up, 1_000_000, Book::Real),
    (0, 1, Side::Down, 2_000_000, Book::Real),
    (0, 2, Side::Up, 3, Book::Real),
    (0, 0, Side::Up, 2_000_000, Book::Paper),
    // R1: 64010.00 → 64005.25, DOWN wins
    (1, 0, Side::Down, 7, Book::Real),
    (1, 1, Side::Up, 1_234_567, Book::Real),
    (1, 2, Side::Down, 1_000_001, Book::Real),
    // R2: 64005.25 → 64005.25 (a tick 1 ms inside the window), tie
    (2, 0, Side::Up, 5, Book::Real),
    (2, 1, Side::Down, 9, Book::Real),
    // R3: locked, no settle tick within the window → void
    (3, 0, Side::Up, 11, Book::Real),
    (3, 2, Side::Down, 13, Book::Real),
    // R4: no lock tick within the window → void
    (4, 1, Side::Up, 17, Book::Real),
    // R5: 64100.00 → 64099.99, DOWN wins
    (5, 1, Side::Up, 21, Book::Real),
    (5, 2, Side::Down, 23, Book::Real),
];

/// What each order of [`ORDERS`] ends as: (status, payout).
fn expected(i: usize) -> (&'static str, i128) {
    let (_, _, _, stake, _) = ORDERS[i];
    match i {
        0 | 2 | 3 | 4 | 6 | 13 => ("won", won(stake)),
        1 | 5 | 12 => ("lost", 0),
        7 | 8 => ("tie", stake),
        9..=11 => ("void", stake),
        _ => unreachable!(),
    }
}

/// The rounds the scenario touches and what they end as.
const ROUNDS: &[(i64, &str)] = &[
    (0, "settled"),
    (1, "settled"),
    (2, "settled"),
    (3, "void"),
    (4, "void"),
    (5, "settled"),
    (6, "settled"),
];

struct Outcome {
    /// Per round of [`ROUNDS`]: the round row.
    rounds: Vec<RoundRow>,
    /// Per order of [`ORDERS`]: (status, payout).
    orders: Vec<(String, Option<String>)>,
    order_ids: Vec<Uuid>,
    round_ids: Vec<Uuid>,
    members: Vec<Uuid>,
}

/// Plays the recorded file on `symbol`: each round's orders are placed while it is open, and
/// `advance-rounds` runs at each boundary. After every run the pool + members sum of each book is
/// the one before the scenario's first stake (BIN-17).
async fn play(h: &H, cases: &UseCases, symbol: (Uuid, &str)) -> Outcome {
    let (sym, code) = symbol;
    let members = vec![h.member().await, h.member().await, h.member().await];
    let sums = (
        h.pool_plus_members(Book::Real).await,
        h.pool_plus_members(Book::Paper).await,
    );
    let mut order_ids = vec![Uuid::nil(); ORDERS.len()];
    for k in 0..=8_i64 {
        h.run_at(cases, 60 * k).await;
        assert_eq!(
            (
                h.pool_plus_members(Book::Real).await,
                h.pool_plus_members(Book::Paper).await
            ),
            sums,
            "pool + members changed by the run at t0 + {}s",
            60 * k
        );
        // orders 10 s into the round that opened now
        h.clock.set(h.at(60 * k + 10));
        for (i, &(rk, m, side, stake, book)) in ORDERS.iter().enumerate() {
            if rk == k {
                let round = h.round(sym, 60 * k).await;
                order_ids[i] = h
                    .place(cases, members[m], code, round, side, stake, book)
                    .await
                    .unwrap_or_else(|e| panic!("order {i}: {e:?}"));
            }
        }
        assert_eq!(
            (
                h.pool_plus_members(Book::Real).await,
                h.pool_plus_members(Book::Paper).await
            ),
            sums,
            "pool + members changed by the stakes of round {k}"
        );
    }
    let mut round_ids = vec![];
    let mut rounds = vec![];
    for &(k, _) in ROUNDS {
        let id = h.round(sym, 60 * k).await;
        round_ids.push(id);
        rounds.push(h.round_row(id).await);
    }
    let mut orders = vec![];
    for id in &order_ids {
        orders.push(h.order_row(*id).await);
    }
    Outcome {
        rounds,
        orders,
        order_ids,
        round_ids,
        members,
    }
}

/// BIN-17 settlement table on the real ledger: win, lose, tie and void (missing settle tick, and
/// missing lock tick), the floor of EXC-11, one `binary_payout` entry per non-losing order, and
/// the pool + members sum unchanged by every round.
#[tokio::test]
async fn recorded_index_settles_win_lose_tie_void() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let (sym, code) = h
        .symbol(1, 1_000_000_000_000, 1_000_000_000_000, true)
        .await;
    let cases = h.cases(index_log(&h.index_symbol, h.t0).await);
    let out = play(&h, &cases, (sym, &code)).await;
    h.set_enabled(sym, false).await;

    // rounds: status and prices from the recorded file
    let tick = |off_ms: i64| {
        format!(
            "index.{}.{}",
            normalize_symbol(&h.index_symbol),
            h.t0.timestamp_millis() + off_ms
        )
    };
    let priced = |r: &RoundRow| (r.1.clone(), r.2.clone(), r.3.clone(), r.4.clone());
    let s = |v: &str| Some(v.to_owned());
    for (i, &(k, status)) in ROUNDS.iter().enumerate() {
        assert_eq!(out.rounds[i].0, status, "round {k}");
    }
    assert_eq!(
        priced(&out.rounds[0]),
        (
            s("64000.1"),
            Some(tick(60_000)),
            s("64010"),
            Some(tick(120_500))
        )
    );
    assert_eq!(
        priced(&out.rounds[1]),
        (
            s("64010"),
            Some(tick(120_500)),
            s("64005.25"),
            Some(tick(180_000))
        )
    );
    assert_eq!(
        priced(&out.rounds[2]),
        (
            s("64005.25"),
            Some(tick(180_000)),
            s("64005.25"),
            Some(tick(241_999))
        )
    );
    // R3: locked on the tick 1 ms inside the window; the settle tick is 500 ms past it
    assert_eq!(
        priced(&out.rounds[3]),
        (s("64005.25"), Some(tick(241_999)), None, None)
    );
    assert_eq!(priced(&out.rounds[4]), (None, None, None, None));
    assert_eq!(
        priced(&out.rounds[5]),
        (
            s("64100"),
            Some(tick(360_000)),
            s("64099.99"),
            Some(tick(420_000))
        )
    );

    // orders: status, payout, one entry per paid order, none for a loser
    for (i, order) in ORDERS.iter().enumerate() {
        let (status, payout) = expected(i);
        assert_eq!(
            out.orders[i],
            (status.to_owned(), Some(payout.to_string())),
            "order {i} {order:?}"
        );
        let round = out.round_ids[ROUNDS.iter().position(|r| r.0 == order.0).unwrap()];
        let entries = h.payout_entries(round, out.order_ids[i]).await;
        assert_eq!(
            entries,
            i64::from(payout > 0),
            "payout entries of order {i}"
        );
    }

    // members: funds − stakes + payouts, per book
    for (m, &member) in out.members.iter().enumerate() {
        for book in [Book::Real, Book::Paper] {
            let net: i128 = ORDERS
                .iter()
                .enumerate()
                .filter(|(_, o)| o.1 == m && o.4 == book)
                .map(|(i, o)| expected(i).1 - o.3)
                .sum();
            assert_eq!(
                h.balance(member, book).await,
                FUNDS + net,
                "member {m} {book:?}"
            );
        }
    }

    // the pool: kept the losing stakes, paid the winners' gains
    let pool_gain = |book: Book| -> i128 {
        ORDERS
            .iter()
            .enumerate()
            .filter(|(_, o)| o.4 == book)
            .map(|(i, o)| o.3 - expected(i).1)
            .sum()
    };
    // (the entries of this test only: other suites may leave stakes that a run refunds)
    assert_eq!(
        h.pool_delta_of(&out.order_ids).await,
        pool_gain(Book::Real) + pool_gain(Book::Paper)
    );
    // the round totals are the stakes and potential payouts of its real orders (BIN-15, BIN-22):
    // the paper UP of 2 000 000 counts in the paper totals only (PAP-7)
    let r0 = &out.rounds[0];
    assert_eq!(
        (r0.5.as_str(), r0.6.as_str()),
        ("1000003", "2000000"),
        "R0 stakes, real book only"
    );
    assert_eq!(
        (r0.7.clone(), r0.8.clone()),
        (
            (won(1_000_000) + won(3)).to_string(),
            won(2_000_000).to_string()
        )
    );
}

/// EXC-22: a second run of the same recorded index file on a fresh index log, with the same orders
/// on another symbol, locks and settles the same rounds at the same prices and tick ids and pays
/// every order the same.
#[tokio::test]
async fn replaying_the_index_file_gives_the_same_results() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let a = h
        .symbol(1, 1_000_000_000_000, 1_000_000_000_000, true)
        .await;
    let b = h
        .symbol(1, 1_000_000_000_000, 1_000_000_000_000, false)
        .await;

    let first = play(
        &h,
        &h.cases(index_log(&h.index_symbol, h.t0).await),
        (a.0, &a.1),
    )
    .await;
    h.set_enabled(a.0, false).await;
    h.set_enabled(b.0, true).await;
    let second = play(
        &h,
        &h.cases(index_log(&h.index_symbol, h.t0).await),
        (b.0, &b.1),
    )
    .await;
    h.set_enabled(b.0, false).await;

    assert_eq!(first.rounds, second.rounds);
    assert_eq!(first.orders, second.orders);
    for (m, (x, y)) in first.members.iter().zip(&second.members).enumerate() {
        for book in [Book::Real, Book::Paper] {
            assert_eq!(
                h.balance(*x, book).await,
                h.balance(*y, book).await,
                "member {m}"
            );
        }
    }
    // replaying the file onto the rounds already settled changes nothing
    let cases = h.cases(index_log(&h.index_symbol, h.t0).await);
    let sums = h.pool_plus_members(Book::Real).await;
    for k in 0..=8 {
        h.run_at(&cases, 60 * k).await;
    }
    for (i, id) in first.round_ids.iter().enumerate() {
        assert_eq!(h.round_row(*id).await, first.rounds[i]);
    }
    assert_eq!(h.pool_plus_members(Book::Real).await, sums);
}

/// BIN-13: a crash between two orders leaves the rest `open`, the round `settling`; the next run
/// settles them, and no order is paid twice. A run repeated on a settled round, and a payout key
/// replayed (the order put back to `open` by hand), post nothing.
#[tokio::test]
async fn settlement_resumes_after_a_crash_and_pays_once() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let (sym, code) = h
        .symbol(1, 1_000_000_000_000, 1_000_000_000_000, true)
        .await;
    // R0: 100 → 101 (UP)
    let ticks = vec![(60_000, "100".to_owned()), (120_000, "101".to_owned())];
    let cases = h.cases(index_from(&h.index_symbol, h.t0, &ticks).await);
    let members = [
        h.member().await,
        h.member().await,
        h.member().await,
        h.member().await,
    ];
    h.run_at(&cases, 0).await;
    let round = h.round(sym, 0).await;
    h.clock.set(h.at(10));
    let sides = [Side::Up, Side::Down, Side::Up, Side::Up];
    let mut ids = vec![];
    for (m, side) in members.iter().zip(sides) {
        ids.push(
            h.place(&cases, *m, &code, round, side, 1_000_000, Book::Real)
                .await
                .unwrap(),
        );
    }
    let sums = h.pool_plus_members(Book::Real).await;
    h.run_at(&cases, 60).await;
    // the 2nd winner crashes after its entry, before its commit
    h.faults.fail.lock().unwrap().insert(ids[2].to_string());
    h.clock.set(h.at(120));
    let err = cases.run_advance_rounds().await;
    assert!(err.is_err(), "a failed order makes the run retry");
    h.set_enabled(sym, false).await;
    assert_eq!(h.round_row(round).await.0, "settling");
    assert_eq!(h.order_row(ids[0]).await.0, "won");
    assert_eq!(h.order_row(ids[1]).await.0, "lost");
    assert_eq!(h.order_row(ids[2]).await, ("open".to_owned(), None));
    assert_eq!(
        h.order_row(ids[3]).await.0,
        "won",
        "the orders after the crash still settle"
    );
    assert_eq!(
        h.payout_entries(round, ids[2]).await,
        0,
        "rolled back with its order"
    );
    assert_eq!(h.pool_plus_members(Book::Real).await, sums);

    // the next run settles the rest and the round
    h.run_at(&cases, 121).await;
    assert_eq!(h.round_row(round).await.0, "settled");
    for (i, id) in ids.iter().enumerate() {
        let want = if sides[i] == Side::Up {
            won(1_000_000)
        } else {
            0
        };
        assert_eq!(
            h.order_row(*id).await.1,
            Some(want.to_string()),
            "order {i}"
        );
        assert_eq!(h.payout_entries(round, *id).await, i64::from(want > 0));
        assert_eq!(
            h.balance(members[i], Book::Real).await,
            FUNDS - 1_000_000 + want
        );
    }
    assert_eq!(h.pool_plus_members(Book::Real).await, sums);

    // repeated runs change nothing
    let pool = h.pool_delta_of(&ids).await;
    assert_eq!(pool, 4 * 1_000_000 - 3 * won(1_000_000));
    h.run_at(&cases, 122).await;
    h.run_at(&cases, 122).await;
    assert_eq!(h.pool_delta_of(&ids).await, pool);

    // the payout key is the last guard: an order back to `open` is closed again without a 2nd entry
    sqlx::query(
        "UPDATE binary_orders SET status = 'open', payout = NULL, settled_at = NULL WHERE id = $1",
    )
    .bind(ids[0])
    .execute(h.deps.db.pool())
    .await
    .unwrap();
    sqlx::query("UPDATE binary_rounds SET status = 'settling' WHERE id = $1")
        .bind(round)
        .execute(h.deps.db.pool())
        .await
        .unwrap();
    h.run_at(&cases, 123).await;
    assert_eq!(
        h.order_row(ids[0]).await,
        ("won".to_owned(), Some(won(1_000_000).to_string()))
    );
    assert_eq!(h.payout_entries(round, ids[0]).await, 1);
    assert_eq!(
        h.balance(members[0], Book::Real).await,
        FUNDS - 1_000_000 + won(1_000_000)
    );
    assert_eq!(h.pool_delta_of(&ids).await, pool);
    assert_eq!(h.round_row(round).await.0, "settled");
}

/// BIN-13: two runs at once on a round of many orders pay each order once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_runs_pay_each_order_once() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let (sym, code) = h
        .symbol(1, 1_000_000_000_000, 1_000_000_000_000, true)
        .await;
    let ticks = vec![(60_000, "100".to_owned()), (120_000, "99".to_owned())];
    let index = index_from(&h.index_symbol, h.t0, &ticks).await;
    let (c1, c2) = (h.cases(index.clone()), h.cases(index));
    h.run_at(&c1, 0).await;
    let round = h.round(sym, 0).await;
    h.clock.set(h.at(10));
    let mut placed = vec![];
    for i in 0..30_i128 {
        let m = h.member().await;
        let side = if i % 3 == 0 { Side::Up } else { Side::Down };
        let stake = 1_000 + i * 7;
        let id = h
            .place(&c1, m, &code, round, side, stake, Book::Real)
            .await
            .unwrap();
        placed.push((m, side, stake, id));
    }
    let sums = h.pool_plus_members(Book::Real).await;
    h.run_at(&c1, 60).await;
    h.clock.set(h.at(120));
    let (r1, r2) = tokio::join!(c1.run_advance_rounds(), c2.run_advance_rounds());
    r1.unwrap();
    r2.unwrap();
    // a run that skipped a locked order leaves it for the next one
    h.run_at(&c1, 121).await;
    h.set_enabled(sym, false).await;
    assert_eq!(h.round_row(round).await.0, "settled");
    for (m, side, stake, id) in &placed {
        let want = if *side == Side::Down { won(*stake) } else { 0 };
        assert_eq!(h.order_row(*id).await.1, Some(want.to_string()));
        assert_eq!(h.payout_entries(round, *id).await, i64::from(want > 0));
        assert_eq!(h.balance(*m, Book::Real).await, FUNDS - stake + want);
    }
    assert_eq!(h.pool_plus_members(Book::Real).await, sums);
}

/// BIN-17 property: random rounds (orders of random members, sides, stakes and books; prices that
/// go up, down, tie or are missing) never change the pool + members sum of a book, and each
/// member ends with funds − stakes + what settlement paid.
#[tokio::test]
async fn random_rounds_conserve_pool_plus_members() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let (sym, code) = h
        .symbol(1, 1_000_000_000_000, 1_000_000_000_000, true)
        .await;
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let mut rnd = move |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    // round k locks at 60(k+1) and settles at 60(k+2): one price per boundary, or none
    let rounds = 6_i64;
    let mut ticks = vec![];
    let mut price = 1_000_i64;
    for b in 1..=rounds + 1 {
        match rnd(5) {
            0 => {} // missing: the round locked or settling here is void
            1 => ticks.push((60_000 * b + 1_500, price.to_string())), // tie with the last
            _ => {
                price += rnd(3) as i64 - 1;
                ticks.push((60_000 * b + rnd(2_001) as i64, format!("{price}.5")));
            }
        }
    }
    let cases = h.cases(index_from(&h.index_symbol, h.t0, &ticks).await);
    let members: Vec<Uuid> = {
        let mut v = vec![];
        for _ in 0..5 {
            v.push(h.member().await);
        }
        v
    };
    let sums = (
        h.pool_plus_members(Book::Real).await,
        h.pool_plus_members(Book::Paper).await,
    );
    let mut placed = vec![];
    for k in 0..=rounds + 2 {
        h.run_at(&cases, 60 * k).await;
        if k < rounds {
            h.clock.set(h.at(60 * k + 1 + rnd(58) as i64));
            let round = h.round(sym, 60 * k).await;
            for _ in 0..(2 + rnd(6)) {
                let m = rnd(5) as usize;
                let side = if rnd(2) == 0 { Side::Up } else { Side::Down };
                let book = if rnd(4) == 0 { Book::Paper } else { Book::Real };
                let stake = 1 + i128::from(rnd(5_000_000));
                let id = h
                    .place(&cases, members[m], &code, round, side, stake, book)
                    .await
                    .unwrap();
                placed.push((m, book, stake, id));
            }
        }
        assert_eq!(
            (
                h.pool_plus_members(Book::Real).await,
                h.pool_plus_members(Book::Paper).await
            ),
            sums,
            "after the run at t0 + {}s",
            60 * k
        );
    }
    h.set_enabled(sym, false).await;
    let mut net = vec![[0_i128; 2]; members.len()];
    for (m, book, stake, id) in &placed {
        let (status, payout) = h.order_row(*id).await;
        assert_ne!(status, "open", "every order settled");
        let payout: i128 = payout.unwrap().parse().unwrap();
        match status.as_str() {
            "won" => assert_eq!(payout, won(*stake)),
            "lost" => assert_eq!(payout, 0),
            _ => assert_eq!(payout, *stake),
        }
        net[*m][usize::from(*book == Book::Paper)] += payout - stake;
    }
    for (m, member) in members.iter().enumerate() {
        assert_eq!(h.balance(*member, Book::Real).await, FUNDS + net[m][0]);
        assert_eq!(h.balance(*member, Book::Paper).await, FUNDS + net[m][1]);
    }
    let ids: Vec<Uuid> = placed.iter().map(|p| p.3).collect();
    let members_net: i128 = net.iter().map(|n| n[0] + n[1]).sum();
    assert_eq!(h.pool_delta_of(&ids).await, -members_net);
}

/// `binary.advance-rounds` is idempotent (ENG-588): a run repeated at the same time changes no
/// round, and a `scheduled` round past its lock time (the scheduler was down) becomes `void`.
#[tokio::test]
async fn advance_rounds_is_idempotent() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let (sym, _) = h.symbol(1, 1_000, 1_000, true).await;
    let ticks = vec![(60_000, "100".to_owned()), (120_000, "100".to_owned())];
    let cases = h.cases(index_from(&h.index_symbol, h.t0, &ticks).await);
    h.run_at(&cases, 0).await;
    let rows = |h: &H| {
        let pool = h.deps.db.pool().clone();
        async move {
            let v: Vec<(String, String, Option<String>, Option<String>)> = sqlx::query_as(
                "SELECT opens_at::text, status::text, open_tick_id, close_tick_id \
                 FROM binary_rounds WHERE symbol_id = $1 ORDER BY opens_at",
            )
            .bind(sym)
            .fetch_all(&pool)
            .await
            .unwrap();
            v
        }
    };
    let once = rows(&h).await;
    assert_eq!(once.len(), 2, "the current and the next round");
    assert_eq!(
        (once[0].1.as_str(), once[1].1.as_str()),
        ("open", "scheduled")
    );
    h.run_at(&cases, 0).await;
    assert_eq!(rows(&h).await, once);
    for t in [60, 60, 120, 120] {
        h.run_at(&cases, t).await;
    }
    let after = rows(&h).await;
    let status = |v: &[(String, String, Option<String>, Option<String>)]| {
        v.iter().map(|r| r.1.clone()).collect::<Vec<_>>()
    };
    // R0 tie without orders, R1 locked at 120 s, R2 open, R3 created ahead
    assert_eq!(status(&after), ["settled", "locked", "open", "scheduled"]);
    assert!(after[1].2.is_some() && after[1].3.is_none());
    h.run_at(&cases, 120).await;
    assert_eq!(rows(&h).await, after);
    // down from t0 + 120 s to t0 + 400 s: R1 has no settle tick, R2 no lock tick (void, BIN-14),
    // R3 was `scheduled` past its lock time (void, BIN-19); then the current and next rounds
    h.run_at(&cases, 400).await;
    h.set_enabled(sym, false).await;
    assert_eq!(
        status(&rows(&h).await),
        ["settled", "void", "void", "void", "open", "scheduled"]
    );
}

/// `placeBinaryOrder` (BIN-10, BIN-15, BIN-21, BIN-22): the refusals, the stake entry to the pool,
/// the round totals, and the idempotency key.
#[tokio::test]
async fn place_binary_order_rules() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    // stakes 10..=1 000 000, exposure 2 000 000 (potential payout of 1 000 000 is 1 833 300)
    let (sym, code) = h.symbol(10, 1_000_000, 2_000_000, true).await;
    let (other, other_code) = h.symbol(10, 1_000_000, 2_000_000, true).await;
    h.set_enabled(other, false).await;
    let cases = h.cases(index_from(&h.index_symbol, h.t0, &[]).await);
    let m = h.member().await;
    let poor = Uuid::now_v7();
    h.run_at(&cases, 0).await;
    let round = h.round(sym, 0).await;
    let next = h.round(sym, 60).await;
    h.clock.set(h.at(10));
    let code_of = |r: Result<Uuid, AppError>| r.map(|_| "").unwrap_or_else(|e| e.code());

    assert_eq!(
        code_of(
            h.place(&cases, m, &code, round, Side::Up, 0, Book::Real)
                .await
        ),
        codes::VALIDATION_FAILED
    );
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, Uuid::now_v7(), Side::Up, 10, Book::Real)
                .await
        ),
        codes::NOT_FOUND
    );
    assert_eq!(
        code_of(
            h.place(&cases, m, &other_code, round, Side::Up, 10, Book::Real)
                .await
        ),
        codes::NOT_FOUND
    );
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, next, Side::Up, 10, Book::Real)
                .await
        ),
        codes::ROUND_NOT_OPEN
    );
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, round, Side::Up, 9, Book::Real)
                .await
        ),
        codes::STAKE_OUT_OF_LIMITS
    );
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, round, Side::Up, 1_000_001, Book::Real)
                .await
        ),
        codes::STAKE_OUT_OF_LIMITS
    );
    assert_eq!(
        code_of(
            h.place(&cases, poor, &code, round, Side::Up, 10, Book::Real)
                .await
        ),
        codes::INSUFFICIENT_FUNDS
    );

    // exposure: UP 1 833 300 potential; a 2nd UP of the same would be 3 666 600 > 2 000 000
    let before = h.balance(m, Book::Real).await;
    let pool = h.pool(Book::Real).await;
    h.place(&cases, m, &code, round, Side::Up, 1_000_000, Book::Real)
        .await
        .unwrap();
    assert_eq!(h.balance(m, Book::Real).await, before - 1_000_000);
    assert_eq!(h.pool(Book::Real).await, pool + 1_000_000);
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, round, Side::Up, 1_000_000, Book::Real)
                .await
        ),
        codes::BINARY_EXPOSURE_LIMIT
    );
    // DOWN offsets it, and then UP fits again
    h.place(&cases, m, &code, round, Side::Down, 1_000_000, Book::Real)
        .await
        .unwrap();
    h.place(&cases, m, &code, round, Side::Up, 1_000_000, Book::Real)
        .await
        .unwrap();
    let r = h.round_row(round).await;
    assert_eq!((r.5.as_str(), r.6.as_str()), ("2000000", "1000000"));
    assert_eq!((r.7.as_str(), r.8.as_str()), ("3666600", "1833300"));
    // refused orders wrote nothing
    assert_eq!(h.balance(m, Book::Real).await, before - 3_000_000);

    // idempotency (LED-20): the same key and order → the first result, nothing written
    let input = PlaceBinaryOrder {
        member_id: m,
        symbol: code.clone(),
        round_id: round,
        side: Side::Down,
        stake: 50,
        book: Book::Paper,
        idempotency_key: "same-key".into(),
    };
    let first = cases.place_binary_order(input.clone()).await.unwrap();
    assert!(!first.replayed);
    let paper = h.balance(m, Book::Paper).await;
    let again = cases.place_binary_order(input.clone()).await.unwrap();
    assert!(again.replayed);
    assert_eq!(again.order.id, first.order.id);
    assert_eq!(h.balance(m, Book::Paper).await, paper);
    let conflict = cases
        .place_binary_order(PlaceBinaryOrder {
            stake: 51,
            ..input.clone()
        })
        .await
        .unwrap_err();
    assert_eq!(conflict.code(), codes::IDEMPOTENCY_CONFLICT);
    // the replay still answers after the round locked
    h.clock.set(h.at(60));
    assert!(cases.place_binary_order(input).await.unwrap().replayed);

    // at locks_at the round takes no order, even before the scheduler locked it
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, round, Side::Up, 10, Book::Real)
                .await
        ),
        codes::ROUND_NOT_OPEN
    );
    // a disabled symbol takes no order
    h.clock.set(h.at(10));
    h.set_enabled(sym, false).await;
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, round, Side::Up, 10, Book::Real)
                .await
        ),
        codes::ROUND_NOT_OPEN
    );

    // leave nothing open: void the rounds and refund
    h.run_at(&cases, 600).await;
    assert_eq!(h.round_row(round).await.0, "void");
    assert_eq!(h.balance(m, Book::Real).await, before);
    assert_eq!(h.balance(m, Book::Paper).await, paper + 50);
}

/// BIN-15, PAP-7, EXC-5: the exposure and the stake totals are per round and book. A free paper
/// DOWN stake does not rebalance the real book (so the real UP cap still holds), paper alone
/// filling its own cap does not block a real stake, and the real totals hold real orders only.
#[tokio::test]
async fn paper_stakes_never_touch_the_real_exposure() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    // potential payout of 1 000 000 is 1 833 300; exposure 2 000 000 takes one, not two
    let (sym, code) = h.symbol(10, 1_000_000, 2_000_000, true).await;
    let cases = h.cases(index_from(&h.index_symbol, h.t0, &[]).await);
    let m = h.member().await;
    h.run_at(&cases, 0).await;
    let round = h.round(sym, 0).await;
    h.clock.set(h.at(10));
    let code_of = |r: Result<Uuid, AppError>| r.map(|_| "").unwrap_or_else(|e| e.code());

    // paper alone fills the paper cap…
    h.place(&cases, m, &code, round, Side::Up, 1_000_000, Book::Paper)
        .await
        .unwrap();
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, round, Side::Up, 1_000_000, Book::Paper)
                .await
        ),
        codes::BINARY_EXPOSURE_LIMIT
    );
    // …and the real book still takes its own
    h.place(&cases, m, &code, round, Side::Up, 1_000_000, Book::Real)
        .await
        .unwrap();
    // paper DOWN rebalances the paper book only: a 2nd real UP stays refused
    h.place(&cases, m, &code, round, Side::Down, 1_000_000, Book::Paper)
        .await
        .unwrap();
    assert_eq!(
        code_of(
            h.place(&cases, m, &code, round, Side::Up, 1_000_000, Book::Real)
                .await
        ),
        codes::BINARY_EXPOSURE_LIMIT
    );
    // while the paper book now takes a 2nd paper UP
    h.place(&cases, m, &code, round, Side::Up, 1_000_000, Book::Paper)
        .await
        .unwrap();

    // the real totals (and the public upStake / downStake) hold the real order only
    let r = h.round_row(round).await;
    assert_eq!((r.5.as_str(), r.6.as_str()), ("1000000", "0"));
    assert_eq!((r.7.as_str(), r.8.as_str()), ("1833300", "0"));
    let paper: (String, String, String, String) = sqlx::query_as(
        "SELECT paper_up_stake::text, paper_down_stake::text, paper_up_potential::text, \
         paper_down_potential::text FROM binary_rounds WHERE id = $1",
    )
    .bind(round)
    .fetch_one(h.deps.db.pool())
    .await
    .unwrap();
    assert_eq!(
        paper,
        (
            "2000000".to_owned(),
            "1000000".to_owned(),
            "3666600".to_owned(),
            "1833300".to_owned()
        )
    );

    // leave nothing open: void the rounds and refund
    h.set_enabled(sym, false).await;
    h.run_at(&cases, 600).await;
    assert_eq!(h.round_row(round).await.0, "void");
}

/// The index of [`H::index_symbol`], failing for every other index symbol in `fail`.
struct FailingIndex {
    inner: IndexLogTicks,
    fail: String,
}

#[async_trait]
impl oxb_mod_binary::IndexTicks for FailingIndex {
    async fn first_at_or_after(
        &self,
        index_symbol: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<oxb_mod_binary::IndexTick>, AppError> {
        if index_symbol == self.fail {
            return Err(AppError::internal("injected index read failure"));
        }
        oxb_mod_binary::IndexTicks::first_at_or_after(&self.inner, index_symbol, at).await
    }
}

/// BIN-13, BIN-19: one round whose index read fails (sorted first among the due rounds) is logged
/// and skipped; the other rounds of the run still lock and settle, and the run ends with a retry.
#[tokio::test]
async fn a_failing_round_does_not_stop_the_run() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let (good, good_code) = h.symbol(1, 1_000_000, 100_000_000, true).await;
    let bad_index = format!("F{}", &h.index_symbol[1..]);
    let (bad, _) = h.symbol(1, 1_000_000, 100_000_000, true).await;
    sqlx::query("UPDATE binary_symbols SET index_symbol = $2 WHERE id = $1")
        .bind(bad)
        .bind(&bad_index)
        .execute(h.deps.db.pool())
        .await
        .unwrap();
    let ticks = vec![(60_000, "100".to_owned()), (120_000, "110".to_owned())];
    let failing = UseCases::new(
        h.deps.db.clone(),
        h.clock.clone(),
        h.deps.guards.clone(),
        Arc::new(PgRoundRepository),
        Arc::new(PgOrderRepository),
        h.faults.clone(),
        Arc::new(FailingIndex {
            inner: IndexLogTicks::new(index_from(&h.index_symbol, h.t0, &ticks).await),
            fail: bad_index.clone(),
        }),
        Arc::new(PgSettlementRepository),
        Arc::new(PgViewRepository),
        h.deps.realtime.clone(),
        h.deps.hub.clone(),
        Arc::new(PgAdminRepository),
        h.deps.audit.clone(),
    );
    h.run_at(&failing, 0).await;
    let (good_r, bad_r) = (h.round(good, 0).await, h.round(bad, 0).await);
    // the failing round comes first among the due ones (ORDER BY locks_at, id)
    sqlx::query("UPDATE binary_rounds SET locks_at = locks_at - interval '1 second' WHERE id = $1")
        .bind(bad_r)
        .execute(h.deps.db.pool())
        .await
        .unwrap();
    h.clock.set(h.at(10));
    let m = h.member().await;
    let before = h.balance(m, Book::Real).await;
    let order = h
        .place(&failing, m, &good_code, good_r, Side::Up, 1_000, Book::Real)
        .await
        .unwrap();

    h.clock.set(h.at(60));
    assert!(failing.run_advance_rounds().await.is_err(), "a retry");
    assert_eq!(h.round_row(good_r).await.0, "locked");
    assert_eq!(h.round_row(bad_r).await.0, "open");
    h.clock.set(h.at(120));
    assert!(failing.run_advance_rounds().await.is_err(), "a retry");
    assert_eq!(h.round_row(good_r).await.0, "settled");
    assert_eq!(h.order_row(order).await.0, "won");
    assert_eq!(h.balance(m, Book::Real).await, before + won(1_000) - 1_000);

    // leave nothing open: with the index back (no tick for the failing one), it is void
    h.set_enabled(good, false).await;
    h.set_enabled(bad, false).await;
    let healthy = h.cases(index_from(&h.index_symbol, h.t0, &ticks).await);
    h.run_at(&healthy, 600).await;
    assert_eq!(h.round_row(bad_r).await.0, "void");
}

/// BIN-13, BIN-14, BIN-23: disabling the quote asset stops new stakes, never the settlement of
/// accepted ones: the open orders of a settling round are still paid.
#[tokio::test]
async fn a_disabled_asset_still_settles_open_orders() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let (sym, code) = h.symbol(1, 1_000_000, 100_000_000, true).await;
    let ticks = vec![(60_000, "100".to_owned()), (120_000, "110".to_owned())];
    let cases = h.cases(index_from(&h.index_symbol, h.t0, &ticks).await);
    h.run_at(&cases, 0).await;
    let round = h.round(sym, 0).await;
    h.clock.set(h.at(10));
    let m = h.member().await;
    let before = h.balance(m, Book::Real).await;
    let order = h
        .place(&cases, m, &code, round, Side::Up, 1_000, Book::Real)
        .await
        .unwrap();
    h.run_at(&cases, 60).await;
    h.set_enabled(sym, false).await;

    let set_usdt = |enabled: bool| {
        let pool = h.deps.db.pool().clone();
        let cache = h.deps.cache.clone();
        async move {
            sqlx::query("UPDATE assets SET enabled = $1 WHERE code = 'USDT'")
                .bind(enabled)
                .execute(&pool)
                .await
                .unwrap();
            cache.delete(&["assets:registry:all"]).await.unwrap();
        }
    };
    set_usdt(false).await;
    h.clock.set(h.at(120));
    let run = cases.run_advance_rounds().await;
    let (status, round_status) = (h.order_row(order).await.0, h.round_row(round).await.0);
    let paid = h.balance(m, Book::Real).await;
    set_usdt(true).await;

    assert!(run.is_ok(), "{run:?}");
    assert_eq!(status, "won");
    assert_eq!(round_status, "settled");
    assert_eq!(paid, before + won(1_000) - 1_000);
}

/// BIN-25, XUI-8 (OXB-15.22): every accepted stake sends its round, so the totals are live while
/// the round takes bets; a replayed stake sends nothing.
#[tokio::test]
async fn a_stake_publishes_the_round_totals() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let (sym, code) = h.symbol(10, 1_000_000, 2_000_000, true).await;
    let frames = Arc::new(Frames::default());
    let cases = h.cases_on(index_from(&h.index_symbol, h.t0, &[]).await, frames.clone());
    let m = h.member().await;
    h.run_at(&cases, 0).await;
    let round = h.round(sym, 0).await;
    h.clock.set(h.at(10));
    let stream = format!("binary.round.{}", code.replace('-', ""));
    let sent = || -> Vec<(String, String)> {
        frames
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|(s, d)| *s == stream && d["id"] == round.to_string().as_str())
            .map(|(_, d)| {
                (
                    d["upStake"].as_str().unwrap().to_owned(),
                    d["downStake"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let before = sent().len();

    let stake = PlaceBinaryOrder {
        member_id: m,
        symbol: code.clone(),
        round_id: round,
        side: Side::Up,
        stake: 100,
        book: Book::Real,
        idempotency_key: format!("k-{}", Uuid::now_v7()),
    };
    cases.place_binary_order(stake.clone()).await.unwrap();
    assert_eq!(sent()[before..], [("100".to_owned(), "0".to_owned())]);

    assert!(cases.place_binary_order(stake).await.unwrap().replayed);
    assert_eq!(sent().len(), before + 1);

    h.place(&cases, m, &code, round, Side::Down, 40, Book::Real)
        .await
        .unwrap();
    assert_eq!(sent().last(), Some(&("100".to_owned(), "40".to_owned())));
}

/// ENG-608: a staff change whose actor id is no id writes nothing, never an audit row without one.
#[tokio::test]
async fn a_symbol_edit_without_an_actor_is_refused() {
    let _serial = SERIAL.lock().await;
    let h = harness!();
    let cases = h.cases(index_log(&h.index_symbol, h.t0).await);
    let (symbol, _) = h.symbol(1, 1_000_000, 1_000_000, true).await;

    let edit = SymbolEdit {
        payout_rate: None,
        min_stake: None,
        max_stake: None,
        max_exposure: None,
        enabled: Some(false),
    };
    let meta = AdminMeta {
        ip: String::new(),
        user_agent: String::new(),
        request_id: String::new(),
    };
    let result = cases
        .admin_update_binary_symbol("not-an-id", symbol, edit, meta)
        .await;
    assert!(result.is_err(), "the edit went through with no actor");

    let (enabled, audited): (bool, i64) = sqlx::query_as(
        "SELECT enabled, (SELECT count(*) FROM admin_audit_events WHERE entity_id = $1::text) \
         FROM binary_symbols WHERE id = $1",
    )
    .bind(symbol)
    .fetch_one(h.deps.db.pool())
    .await
    .unwrap();
    assert!(enabled, "the symbol is unchanged");
    assert_eq!(audited, 0);
}
