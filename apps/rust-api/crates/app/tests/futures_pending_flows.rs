//! Flow tests of futures placement (FUT-12, FUT-13) on Postgres: `placeFuturesOrder`, the
//! projector and the sweep of stale `pending` orders on their real repositories, the real ledger
//! (`FuturesLedger`) and a real perp matching shard (`run_shard`) on the memory event log, behind
//! a [`Faulty`] matching that fails the place append before or after storing the command.
//!
//! - an append whose outcome is unknown keeps the hold and answers the `pending` order (202), not
//!   an error; when the command was never stored, the sweep rejects it (`engine_unavailable`) and
//!   releases the hold once its deadline has passed, exactly once;
//! - when the command was stored (a lost ack), the engine books it with its hold: a fill against
//!   it settles and the projector reaches the head (it used to stop on the released hold);
//! - a place command delivered after the sweep released its order (past its deadline) is rejected
//!   by the engine (`deadline_passed`) and never reaches the book;
//! - a place command stored twice (past the log's duplicate window) applies once (FUT-22): the
//!   copy's reject never ends the order working in the book, nor releases its hold.
//!
//! The memory event log stamps records with the test's clock, so a late delivery is a clock step.
//!
//! Needs `TEST_DATABASE_URL` (a Postgres migrated by `oxb_bin_cli migrate up`); skipped when unset.
//! Every test uses its own settle asset, market, members and shard number.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use oxb_app::Runtime;
use oxb_app::adapters::{FuturesAudit, FuturesBook, FuturesDepth, FuturesLedger, FuturesMatching};
use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::{AppError, Clock, FixedClock};
use oxb_kernel_platform::Deps;
use oxb_kernel_testkit::{Arg, exec, fetch_i64, fetch_string};
use oxb_mod_futures::app::{
    Answers, Engine, EngineRisk, EntryKind, Feeds, FundingRateRow, Funds, FundsAccount, FundsEntry,
    FundsPosting, LedgerSide, Matching, PlaceFuturesOrder, PlaceFuturesOrderInput, UseCases,
};
use oxb_mod_futures::domain::{
    Answer, EngineEvent, EngineOrder, MarketSpec, OrderRequest, OrderStatus, OrderType, Outcome,
    PLACE_CLOCK_SKEW, Side, TimeInForce,
};
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_spot::app::matching_service::{MemorySnapshotStore, ShardSettings, run_shard};
use rust_decimal::Decimal;
use tokio::sync::oneshot;
use uuid::Uuid;

/// `FUTURES_PLACE_TTL_S` of the harness.
const TTL: Duration = Duration::from_secs(30);

/// What a member is funded with: 10 000 USDT in minor units (scale 6).
const FUNDS: i128 = 10_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Every append goes through.
    Pass,
    /// Fails before anything is stored.
    FailUnsent,
    /// Stores the command, then fails (the ack is lost).
    LoseAck,
    /// Fails now and keeps the command, for [`Faulty::deliver`] to store later (a late delivery).
    Late,
    /// Stores the command and keeps a copy, for [`Faulty::deliver_copy`] to store again (an
    /// append retried past the log's duplicate window).
    Twice,
}

/// The real perp matching on the event log, its place append failing as [`Mode`] says.
struct Faulty {
    inner: FuturesMatching,
    mode: Mutex<Mode>,
    /// The place command [`Mode::Late`] held back.
    held: Mutex<Option<(u32, String, EngineOrder)>>,
}

impl Faulty {
    /// Stores the held place command now; its sequence.
    async fn deliver(&self) -> u64 {
        let (shard, symbol, order) = self.held.lock().unwrap().take().expect("a held command");
        self.inner.place(shard, &symbol, &order).await.unwrap()
    }

    /// Stores the kept copy again under another message id (past the duplicate window, EXC-21);
    /// its sequence.
    async fn deliver_copy(&self) -> u64 {
        let (shard, symbol, order) = self.held.lock().unwrap().take().expect("a kept copy");
        self.inner
            .place_as(shard, &symbol, &order, &format!("test:copy:{}", order.id))
            .await
            .unwrap()
    }

    fn set(&self, mode: Mode) {
        *self.mode.lock().unwrap() = mode;
    }
}

#[async_trait]
impl Matching for Faulty {
    async fn backlog(&self, shard: u32) -> Result<u64, AppError> {
        self.inner.backlog(shard).await
    }
    async fn head(&self, shard: u32) -> Result<u64, AppError> {
        self.inner.head(shard).await
    }
    async fn open(&self, shard: u32, symbol: &str, spec: &MarketSpec) -> Result<u64, AppError> {
        self.inner.open(shard, symbol, spec).await
    }
    async fn place(&self, shard: u32, symbol: &str, order: &EngineOrder) -> Result<u64, AppError> {
        let mode = *self.mode.lock().unwrap();
        match mode {
            Mode::Pass => return self.inner.place(shard, symbol, order).await,
            Mode::FailUnsent => {}
            Mode::LoseAck => {
                self.inner.place(shard, symbol, order).await?;
            }
            Mode::Late => {
                *self.held.lock().unwrap() = Some((shard, symbol.to_owned(), *order));
            }
            Mode::Twice => {
                *self.held.lock().unwrap() = Some((shard, symbol.to_owned(), *order));
                return self.inner.place(shard, symbol, order).await;
            }
        }
        Err(AppError::new(
            503,
            "ENGINE_UNAVAILABLE",
            "injected append failure",
        ))
    }
    async fn place_as(
        &self,
        shard: u32,
        symbol: &str,
        order: &EngineOrder,
        msg_id: &str,
    ) -> Result<u64, AppError> {
        self.inner.place_as(shard, symbol, order, msg_id).await
    }
    async fn cancel(
        &self,
        shard: u32,
        symbol: &str,
        order: u64,
        member: Uuid,
    ) -> Result<u64, AppError> {
        self.inner.cancel(shard, symbol, order, member).await
    }
    async fn cancel_all(&self, shard: u32, symbol: &str, member: Uuid) -> Result<u64, AppError> {
        self.inner.cancel_all(shard, symbol, member).await
    }
    async fn answer(
        &self,
        shard: u32,
        seq: u64,
        wait: Duration,
    ) -> Result<Option<Answer>, AppError> {
        self.inner.answer(shard, seq, wait).await
    }
    async fn answers(&self, shard: u32, from: u64) -> Result<Box<dyn Answers>, AppError> {
        self.inner.answers(shard, from).await
    }
}

/// The newest mark, set by the test.
#[derive(Default)]
struct TestFeeds {
    mark: Mutex<BTreeMap<String, u64>>,
}

#[async_trait]
impl Feeds for TestFeeds {
    async fn mark(&self, symbol: &str) -> Result<Option<u64>, AppError> {
        Ok(self.mark.lock().unwrap().get(symbol).copied())
    }

    async fn funding(&self, _: &str, _: usize) -> Result<Vec<FundingRateRow>, AppError> {
        Ok(Vec::new())
    }
}

struct H {
    deps: Deps,
    clock: Arc<FixedClock>,
    funds: Arc<FuturesLedger>,
    matching: Arc<Faulty>,
    cases: Arc<UseCases>,
    symbol: String,
    code: String,
    asset: Uuid,
    shard: u32,
    /// Stops the shard.
    stop: Option<oneshot::Sender<()>>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Drop for H {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        for t in &self.tasks {
            t.abort();
        }
    }
}

fn hex8() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_uppercase()
}

async fn harness(mode: Mode) -> Option<H> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter("warn")
        .try_init();
    let symbol = format!("Q{}PERP", &hex8()[..7]);
    let shard = 1_000 + u32::try_from(Uuid::new_v4().as_u128() % 2_000_000_000).unwrap();
    let shards = format!("{symbol}={shard}");
    let cfg = Config::from_vars(&Vars::from_pairs([
        ("DATABASE_URL", url.as_str()),
        ("ENGINE_SHARDS", shards.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ]))
    .unwrap();
    let rt = Runtime::build(cfg).await.unwrap();
    let clock = Arc::new(FixedClock::new(Utc::now()));
    let mut deps = rt.deps.clone();
    deps.clock = clock.clone();
    // the log stores records at the test's time
    let stamp = clock.clone();
    deps.eventlog = Arc::new(MemoryEventLog::with_stamp(Arc::new(move || {
        u64::try_from(stamp.now().timestamp_millis()).unwrap()
    })));

    // a settle asset and a market of this test only
    let code = format!("T{}", hex8());
    let asset = Uuid::new_v4();
    exec(
        &deps.db,
        "INSERT INTO assets (id, code, name, scale, enabled, updated_at) VALUES ($1::uuid, $2, $2, 6, true, now())",
        &[Arg::from(&asset.to_string()), Arg::from(&code)],
    )
    .await;
    exec(
        &deps.db,
        "INSERT INTO futures_markets (symbol, base_code, settle_asset_id, settle_code, settle_scale, tick_size, step_size, min_notional) \
         VALUES ($1, 'BTC', $2::uuid, $3, 6, 0.1, 0.001, 5)",
        &[Arg::from(&symbol), Arg::from(&asset.to_string()), Arg::from(&code)],
    )
    .await;

    let matching = Arc::new(Faulty {
        inner: FuturesMatching::new(&deps),
        mode: Mutex::new(mode),
        held: Mutex::new(None),
    });
    let feeds = Arc::new(TestFeeds::default());
    feeds.mark.lock().unwrap().insert(symbol.clone(), 1_000);
    let funds = Arc::new(FuturesLedger::new(&deps));
    let cases = Arc::new(UseCases::new(
        deps.db.clone(),
        deps.clock.clone(),
        funds.clone(),
        Engine {
            matching: matching.clone(),
            shards: BTreeMap::from([(symbol.clone(), shard)]),
            max_inflight: 1_000,
            liq_fee_bps: 50,
            place_ttl: TTL,
        },
        Arc::new(EngineRisk),
        feeds,
        Arc::new(FuturesAudit::new(&deps)),
        Arc::new(FuturesBook::new(&deps)),
        Arc::new(FuturesDepth::new(MarketdataModule::new(&deps).depth())),
        deps.realtime.clone(),
        deps.guards.clone(),
    ));

    let (stop, stopped) = oneshot::channel::<()>();
    let log = deps.eventlog.clone();
    let mut tasks = vec![tokio::spawn(async move {
        let _ = run_shard(
            log,
            Arc::new(MemorySnapshotStore::default()),
            ShardSettings::perp(shard),
            async {
                let _ = stopped.await;
            },
        )
        .await;
    })];
    for p in cases.projectors() {
        tasks.push(tokio::spawn(p.run()));
    }
    Some(H {
        deps,
        clock,
        funds,
        matching,
        cases,
        symbol,
        code,
        asset,
        shard,
        stop: Some(stop),
        tasks,
    })
}

macro_rules! harness {
    ($mode:expr) => {
        match harness($mode).await {
            Some(h) => h,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate up`)");
                return;
            }
        }
    };
}

impl H {
    /// A new member with [`FUNDS`] in the `available` of its futures wallet.
    async fn member(&self) -> Uuid {
        let m = Uuid::new_v4();
        let mut tx = self.deps.db.begin().await.unwrap();
        self.funds
            .post(
                &mut tx,
                &FundsEntry {
                    idempotency_key: format!("test:deposit:{m}"),
                    kind: EntryKind::Deposit,
                    reference: None,
                    asset_id: self.asset,
                    postings: vec![
                        FundsPosting {
                            account: FundsAccount::System(format!("test_faucet:{}", self.code)),
                            side: LedgerSide::Debit,
                            amount: FUNDS,
                        },
                        FundsPosting {
                            account: FundsAccount::Available(m),
                            side: LedgerSide::Credit,
                            amount: FUNDS,
                        },
                    ],
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        m
    }

    async fn available(&self, m: Uuid) -> i128 {
        let mut tx = self.deps.db.begin().await.unwrap();
        let v = self.funds.available(&mut tx, m, self.asset).await.unwrap();
        tx.commit().await.unwrap();
        v
    }

    /// A GTC limit order of 0.1 BTC at 100 USDT on `side`.
    async fn limit(&self, member: Uuid, side: Side) -> PlaceFuturesOrder {
        self.cases
            .place_futures_order(PlaceFuturesOrderInput {
                member_id: member,
                symbol: self.symbol.clone(),
                request: OrderRequest {
                    side,
                    order_type: OrderType::Limit,
                    time_in_force: Some(TimeInForce::Gtc),
                    price: Some(Decimal::from_str("100").unwrap()),
                    quantity: Some(Decimal::from_str("0.1").unwrap()),
                    reduce_only: false,
                    stop_price: None,
                    working_type: None,
                    close_position: false,
                    take_profit_price: None,
                    stop_loss_price: None,
                },
                client_order_id: None,
                idempotency_key: Uuid::new_v4().to_string(),
            })
            .await
            .expect("an unknown append answers the pending order, not an error")
    }

    /// The order's hold left (hold − taken), minor units.
    async fn hold_left(&self, id: i64) -> i128 {
        i128::from(
            fetch_i64(
                &self.deps.db,
                "SELECT (hold_amount - hold_taken)::bigint FROM futures_orders WHERE id = $1::bigint",
                &[Arg::from(&id.to_string())],
            )
            .await,
        )
    }

    async fn status(&self, member: Uuid, id: i64) -> (OrderStatus, Option<String>) {
        let o = self.cases.get_futures_order(member, id).await.unwrap();
        (o.status, o.reject_reason)
    }

    /// Waits until the projector is at the head of the shard's command log.
    async fn settled(&self) {
        let head = self.matching.head(self.shard).await.unwrap();
        for _ in 0..100 {
            let at = fetch_string(
                &self.deps.db,
                "SELECT COALESCE((SELECT last_seq FROM futures_projection_cursors WHERE shard = $1::int), 0)::text",
                &[Arg::from(&self.shard.to_string())],
            )
            .await;
            if at.parse::<u64>().unwrap() >= head {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the projector did not reach {head}");
    }

    async fn sweep(&self) -> usize {
        self.cases
            .sweep_pending_orders(Duration::from_secs(5))
            .await
            .unwrap()
            .released
    }

    fn past_deadline(&self) {
        self.clock
            .advance(TTL + PLACE_CLOCK_SKEW + Duration::from_secs(1));
    }
}

#[tokio::test]
async fn an_unsent_place_keeps_its_hold_until_the_sweep_releases_it_once() {
    let h = harness!(Mode::FailUnsent);
    let m = h.member().await;

    let placed = h.limit(m, Side::Buy).await;
    assert!(!placed.answered, "an unknown append is 202");
    assert_eq!(placed.order.status, OrderStatus::Pending);
    let hold = h.hold_left(placed.order.id).await;
    assert!(hold > 0);
    assert_eq!(h.available(m).await, FUNDS - hold, "the hold stays");

    // the deadline has not passed: nothing moves
    h.settled().await;
    assert_eq!(h.sweep().await, 0);
    assert_eq!(h.status(m, placed.order.id).await.0, OrderStatus::Pending);

    h.past_deadline();
    assert_eq!(h.sweep().await, 1);
    assert_eq!(
        h.status(m, placed.order.id).await,
        (OrderStatus::Rejected, Some("engine_unavailable".into()))
    );
    assert_eq!(h.available(m).await, FUNDS, "the hold is released");

    // replay-safe: a second run releases nothing more
    assert_eq!(h.sweep().await, 0);
    assert_eq!(h.available(m).await, FUNDS);
}

#[tokio::test]
async fn a_lost_ack_books_the_order_with_its_hold_and_its_fill_settles() {
    let h = harness!(Mode::LoseAck);
    let buyer = h.member().await;
    let seller = h.member().await;

    let placed = h.limit(buyer, Side::Buy).await;
    assert!(!placed.answered);
    let hold = h.hold_left(placed.order.id).await;
    assert_eq!(h.available(buyer).await, FUNDS - hold);

    // the engine booked the stored command; the projector moves the order on, its hold kept
    h.settled().await;
    assert_eq!(h.status(buyer, placed.order.id).await.0, OrderStatus::New);
    assert_eq!(h.hold_left(placed.order.id).await, hold);

    // a fill against it settles: the projector takes the margin from the open hold and reaches
    // the head (on a released hold it stopped there for good)
    h.matching.set(Mode::Pass);
    let sold = h.limit(seller, Side::Sell).await;
    assert!(sold.answered);
    h.settled().await;
    assert_eq!(
        h.status(buyer, placed.order.id).await.0,
        OrderStatus::Filled
    );

    h.past_deadline();
    assert_eq!(h.sweep().await, 0, "the sweep leaves a booked order alone");
    assert_eq!(
        h.status(buyer, placed.order.id).await.0,
        OrderStatus::Filled
    );
}

#[tokio::test]
async fn a_place_delivered_after_the_sweep_released_it_is_rejected_never_booked() {
    let h = harness!(Mode::Late);
    let m = h.member().await;

    let placed = h.limit(m, Side::Buy).await;
    assert!(!placed.answered);

    // past the deadline the sweep finds no stored command: it rejects and releases
    h.settled().await;
    h.past_deadline();
    assert_eq!(h.sweep().await, 1);
    assert_eq!(h.available(m).await, FUNDS, "the hold is released");

    // the held command reaches the log now, after its deadline
    let seq = h.matching.deliver().await;
    let answer = h
        .matching
        .answer(h.shard, seq, Duration::from_secs(5))
        .await
        .unwrap()
        .expect("the engine answers the late command");
    let id = u64::try_from(placed.order.id).unwrap();
    assert_eq!(
        answer.outcome,
        Outcome::Events(vec![EngineEvent::Rejected {
            order: id,
            reason: "deadline_passed",
        }]),
        "a command stored after its deadline never reaches the book"
    );

    // the projector's reject of the released order changes nothing
    h.settled().await;
    assert_eq!(
        h.status(m, placed.order.id).await,
        (OrderStatus::Rejected, Some("engine_unavailable".into()))
    );
    assert_eq!(h.available(m).await, FUNDS);
    assert_eq!(h.sweep().await, 0);
}

#[tokio::test]
async fn a_place_stored_twice_never_ends_the_working_order() {
    // FUT-22 (OXB-15.5): the same place command stored again past the log's duplicate window is
    // answered `duplicate_order` while the order rests, or `deadline_passed` once its deadline
    // passed; the projector knows the copy by the order's `place_seq` and changes nothing
    let h = harness!(Mode::Twice);
    let buyer = h.member().await;
    let seller = h.member().await;

    let placed = h.limit(buyer, Side::Buy).await;
    assert!(placed.answered);
    h.settled().await;
    assert_eq!(h.status(buyer, placed.order.id).await.0, OrderStatus::New);
    let hold = h.hold_left(placed.order.id).await;
    assert!(hold > 0);

    h.past_deadline();
    let seq = h.matching.deliver_copy().await;
    let answer = h
        .matching
        .answer(h.shard, seq, Duration::from_secs(5))
        .await
        .unwrap()
        .expect("the engine answers the copy");
    let id = u64::try_from(placed.order.id).unwrap();
    assert_eq!(
        answer.outcome,
        Outcome::Events(vec![EngineEvent::Rejected {
            order: id,
            reason: "deadline_passed",
        }])
    );
    h.settled().await;
    assert_eq!(
        h.status(buyer, placed.order.id).await,
        (OrderStatus::New, None),
        "the copy's reject does not end the working order"
    );
    assert_eq!(h.hold_left(placed.order.id).await, hold, "its hold stays");
    assert_eq!(h.available(buyer).await, FUNDS - hold);

    // the order still trades in the book, on its hold
    h.matching.set(Mode::Pass);
    let sold = h.limit(seller, Side::Sell).await;
    assert!(sold.answered);
    h.settled().await;
    assert_eq!(
        h.status(buyer, placed.order.id).await.0,
        OrderStatus::Filled
    );
}
