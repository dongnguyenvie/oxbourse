//! Flow tests of spot placement (SPT-11, SPT-13, SPT-14) on Postgres: `placeSpotOrder`, the
//! projector and the sweep of stale `pending` orders on their real repositories, the real ledger
//! (`SpotLedger`) and a real matching shard (`run_shard`) on the memory event log, behind a
//! [`Faulty`] matching that fails the place append before or after storing the command.
//!
//! - an append whose outcome is unknown keeps the hold and the `pending` order; when the command
//!   was never stored, the sweep rejects it (`engine_unavailable`) and releases the hold once it
//!   is stale, exactly once;
//! - when the command was stored (a lost ack), the engine books it and the order keeps its hold:
//!   the sweep leaves it alone;
//! - a place command delivered after the sweep released its order (past its deadline) is rejected
//!   by the engine (`deadline_passed`) and never rests on the released hold;
//! - the market-maker bot (PAP-13) on these use cases quotes again after a restart, and once its
//!   bids are filled up to the inventory limit it bids no more;
//! - `adminGetMmBot` (XAD-22) sums the bot's fills per market, as maker and as taker.
//!
//! The memory event log stamps records with the test's clock, so a late delivery is a clock step.
//!
//! Needs `TEST_DATABASE_URL` (a Postgres migrated by `oxb_bin_cli migrate up`); skipped when unset.
//! Every test uses its own market, member and shard number.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use oxb_app::Runtime;
use oxb_app::adapters::{
    LedgerAdmin, PaperSpotOrders, SpotAssets, SpotAudit, SpotDepth, SpotLedger, SpotMatching,
    SpotNotify,
};
use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::paging::PageInput;
use oxb_kernel_core::{AppError, Clock, FixedClock};
use oxb_kernel_platform::Deps;
use oxb_mod_ledger::port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side as LedgerSide,
    SubBalance, WalletType,
};
use oxb_mod_ledger::{Ledger, LedgerModule};
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_paper::mm_bot::{self, MmConfig, MmIndex, MmTick};
use oxb_mod_spot::app::matching_service::{MemorySnapshotStore, ShardSettings, run_shard};
use oxb_mod_spot::app::{
    Answers, Engine, Matching, MmControl, MmSettings, PlaceSpotOrderInput, UseCases,
};
use oxb_mod_spot::domain::{
    Answer, EngineEvent, EngineOrder, MarketSpec, OrderRequest, OrderStatus, OrderType, Outcome,
    PLACE_CLOCK_SKEW, Side, TimeInForce,
};
use oxb_mod_spot::infra::{self as spot_infra, NewMarketRow};
use rust_decimal::Decimal;
use tokio::sync::oneshot;
use uuid::Uuid;

/// `SPOT_PLACE_TTL_S` of the harness.
const TTL: Duration = Duration::from_secs(30);

/// What a member is funded with, in USDT minor units.
const FUNDS: i128 = 1_000_000_000_000;

/// What the place append does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Appends normally.
    Healthy,
    /// Fails before anything is stored.
    FailUnsent,
    /// Stores the command, then fails (the ack is lost).
    LoseAck,
    /// Fails now and keeps the command, for [`Faulty::deliver`] to store later (a late delivery).
    Late,
}

/// The real matching on the event log, its place append failing as [`Mode`] says.
struct Faulty {
    inner: SpotMatching,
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
}

#[async_trait]
impl Matching for Faulty {
    async fn busy(&self, shard: u32, max_inflight: usize) -> Result<bool, AppError> {
        self.inner.busy(shard, max_inflight).await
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
            Mode::Healthy => return self.inner.place(shard, symbol, order).await,
            Mode::FailUnsent => {}
            Mode::LoseAck => {
                self.inner.place(shard, symbol, order).await?;
            }
            Mode::Late => {
                *self.held.lock().unwrap() = Some((shard, symbol.to_owned(), *order));
            }
        }
        Err(AppError::new(
            503,
            "ENGINE_UNAVAILABLE",
            "injected append failure",
        ))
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

struct H {
    deps: Deps,
    clock: Arc<FixedClock>,
    ledger: Arc<Ledger>,
    matching: Arc<Faulty>,
    usdt: Uuid,
    cases: Arc<UseCases>,
    symbol: String,
    shard: u32,
    /// Stops the shard and the projector.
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

async fn harness(mode: Mode) -> Option<H> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter("warn")
        .try_init();
    let cfg = Config::from_vars(&Vars::from_pairs([
        ("DATABASE_URL", url.as_str()),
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
    let ledger = LedgerModule::new(&deps, Arc::new(LedgerAdmin::new(&deps))).ledger();
    let usdt = oxb_app::adapters::LedgerAssets::new(&deps)
        .enabled("USDT")
        .await
        .unwrap()
        .expect("USDT in the registry")
        .id;

    // a fresh shard number: the projection cursor of a shard outlives the memory log
    let tag = Uuid::now_v7().as_u128();
    let shard = u32::try_from(tag % 1_000_000_000).unwrap() + 1_000;
    let symbol = format!("S{:08X}USDT", u32::try_from(tag % 0xFFFF_FFFF).unwrap());
    let mut tx = deps.db.begin().await.unwrap();
    spot_infra::insert_market(
        &mut tx,
        &NewMarketRow {
            symbol: &symbol,
            base_asset_id: Uuid::now_v7(),
            quote_asset_id: usdt,
            base_scale: 8,
            quote_scale: 6,
            tick_size: "0.01".into(),
            step_size: "0.0001".into(),
            min_notional: "1".into(),
            price_band_bps: 1_000,
            maker_fee_bps: 10,
            taker_fee_bps: 10,
            market_max_slippage_bps: 100,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let matching = Arc::new(Faulty {
        inner: SpotMatching::new(&deps),
        mode: Mutex::new(mode),
        held: Mutex::new(None),
    });
    let cases = Arc::new(UseCases::new(
        deps.db.clone(),
        deps.clock.clone(),
        deps.jobs.clone(),
        deps.events.clone(),
        Arc::new(SpotLedger::new(&deps)),
        Arc::new(SpotNotify::new(&deps)),
        Engine {
            matching: matching.clone(),
            depth: Arc::new(SpotDepth::new(MarketdataModule::new(&deps).depth())),
            shards: BTreeMap::from([(symbol.clone(), shard)]),
            max_inflight: 1_000,
            place_ttl: TTL,
        },
        deps.guards.clone(),
        Arc::new(SpotAssets::new(&deps)),
        Arc::new(SpotAudit::new(&deps)),
    ));

    let (stop, stopped) = oneshot::channel::<()>();
    let log = deps.eventlog.clone();
    let mut tasks = vec![tokio::spawn(async move {
        let _ = run_shard(
            log,
            Arc::new(MemorySnapshotStore::default()),
            ShardSettings::spot(shard),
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
        ledger,
        matching,
        usdt,
        cases,
        symbol,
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
    fn key(&self, owner: Owner) -> AccountKey {
        AccountKey {
            owner,
            asset_id: self.usdt,
            book: Book::Real,
            wallet_type: WalletType::Spot,
            sub_balance: SubBalance::Available,
        }
    }

    /// A new member with [`FUNDS`] USDT in the real spot wallet.
    async fn member(&self) -> Uuid {
        let m = Uuid::now_v7();
        self.fund(m, self.usdt).await;
        m
    }

    /// Credits [`FUNDS`] minor units of `asset_id` to the member's real spot wallet.
    async fn fund(&self, m: Uuid, asset_id: Uuid) {
        let key = |owner| AccountKey {
            asset_id,
            ..self.key(owner)
        };
        let mut tx = self.deps.db.begin().await.unwrap();
        let from = self
            .ledger
            .account(&mut tx, &key(Owner::System("test_funding".into())))
            .await
            .unwrap();
        let to = self
            .ledger
            .account(&mut tx, &key(Owner::Member(m)))
            .await
            .unwrap();
        self.ledger
            .post(
                &mut tx,
                &NewEntry {
                    idempotency_key: format!("test:fund:{m}:{asset_id}"),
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

    /// The member's open orders on the market as `(id, side, quantity)`.
    async fn open_orders(&self, member: Uuid) -> Vec<(i64, String, Decimal)> {
        let page = PageInput {
            first: 50,
            after: None,
        };
        self.cases
            .list_spot_open_orders(member, Some(&self.symbol), &page)
            .await
            .unwrap()
            .data
            .into_iter()
            .map(|o| {
                let quantity = o.quantity.as_deref().unwrap().parse().unwrap();
                (o.id, o.side.to_string(), quantity)
            })
            .collect()
    }

    /// Waits until the member has `count` resting bids, none of them in `old`; their ids.
    async fn bids(&self, member: Uuid, count: usize, old: &[i64]) -> Vec<(i64, Decimal)> {
        let mut seen = Vec::new();
        for _ in 0..100 {
            seen = self.open_orders(member).await;
            let fresh: Vec<_> = seen
                .iter()
                .filter(|(id, side, _)| side == "buy" && !old.contains(id))
                .map(|(id, _, q)| (*id, *q))
                .collect();
            if fresh.len() == count {
                return fresh;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no {count} new bids; open orders: {seen:?}");
    }

    /// The bot of `member` on this market, quoting around 100 USDT until it is aborted.
    fn mm_bot(&self, member: Uuid) -> tokio::task::JoinHandle<()> {
        let vars = BTreeMap::from([
            ("MM_ENABLED", "true".to_owned()),
            ("MM_MEMBER_ID", member.to_string()),
            ("MM_SYMBOLS", self.symbol.clone()),
            ("MM_LEVELS", "2".to_owned()),
            ("MM_SIZE", "0.1".to_owned()),
            ("MM_MAX_INVENTORY", "0.15".to_owned()),
            ("MM_SKEW_BPS", "0".to_owned()),
            ("MM_REFRESH_MS", "100".to_owned()),
            // longer than `bids` waits: a restarted bot must quote with its first ladder
            ("MM_MAX_AGE_MS", "8000".to_owned()),
            ("MM_MAX_ORDERS_PER_SEC", "1000".to_owned()),
            ("MM_KILL_FILE", "/nonexistent/mm.kill".to_owned()),
        ]);
        let config = MmConfig::from_lookup(|k| vars.get(k).cloned(), "test").unwrap();
        let orders = Arc::new(PaperSpotOrders::on(self.cases.clone()));
        tokio::spawn(mm_bot::run(
            config,
            orders,
            Arc::new(SteadyIndex),
            std::future::pending(),
        ))
    }

    /// The member's real spot USDT `(available, locked)`.
    async fn balances(&self, member: Uuid) -> (i128, i128) {
        let rows = self
            .ledger
            .member_balances(self.deps.db.conn(), member, self.usdt, Book::Real, false)
            .await
            .unwrap();
        let of = |s: SubBalance| {
            rows.iter()
                .filter(|b| b.wallet_type == WalletType::Spot && b.sub_balance == s)
                .map(|b| b.balance.minor())
                .sum::<i128>()
        };
        (of(SubBalance::Available), of(SubBalance::Locked))
    }

    /// A limit buy of 1 at 100 USDT: holds 100 USDT (100 000 000 minor).
    async fn buy(&self, member: Uuid) -> oxb_mod_spot::app::PlaceSpotOrder {
        self.cases
            .place_spot_order(PlaceSpotOrderInput {
                member_id: member,
                symbol: self.symbol.clone(),
                request: OrderRequest {
                    side: Side::Buy,
                    order_type: OrderType::Limit,
                    time_in_force: Some(TimeInForce::Gtc),
                    price: Some(Decimal::from_str("100").unwrap()),
                    quantity: Some(Decimal::ONE),
                    quote_quantity: None,
                },
                client_order_id: None,
                idempotency_key: Uuid::now_v7().to_string(),
            })
            .await
            .expect("an unknown append answers the pending order, not an error")
    }

    async fn status(&self, member: Uuid, id: i64) -> (OrderStatus, Option<String>) {
        let o = self.cases.get_spot_order(member, id).await.unwrap();
        (o.status, o.reject_reason)
    }

    /// Waits until the projector is at the head of the shard's command log.
    async fn settled(&self) {
        let head = self.cases_head().await;
        for _ in 0..100 {
            let at = spot_infra::cursor(self.deps.db.conn(), i32::try_from(self.shard).unwrap())
                .await
                .unwrap();
            if u64::try_from(at).unwrap() >= head {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the projector did not reach {head}");
    }

    async fn cases_head(&self) -> u64 {
        SpotMatching::new(&self.deps)
            .head(self.shard)
            .await
            .unwrap()
    }
}

/// 100 USDT in minor units (scale 6).
const HOLD: i128 = 100_000_000;

#[tokio::test]
async fn an_unsent_place_keeps_its_hold_until_the_sweep_releases_it_once() {
    let h = harness!(Mode::FailUnsent);
    let m = h.member().await;

    let placed = h.buy(m).await;
    assert!(!placed.answered, "an unknown append is 202");
    assert_eq!(placed.order.status, OrderStatus::Pending);
    assert_eq!(h.balances(m).await, (FUNDS - HOLD, HOLD), "the hold stays");

    // the deadline has not passed: nothing moves
    h.settled().await;
    let swept = h
        .cases
        .sweep_pending_orders(Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(swept.released, 0);
    assert_eq!(h.status(m, placed.order.id).await.0, OrderStatus::Pending);

    h.clock
        .advance(TTL + PLACE_CLOCK_SKEW + Duration::from_secs(1));
    let swept = h
        .cases
        .sweep_pending_orders(Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(swept.released, 1);
    assert_eq!(
        h.status(m, placed.order.id).await,
        (OrderStatus::Rejected, Some("engine_unavailable".into()))
    );
    assert_eq!(h.balances(m).await, (FUNDS, 0), "the hold is released");

    // replay-safe: a second run releases nothing more
    let swept = h
        .cases
        .sweep_pending_orders(Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(swept.released, 0);
    assert_eq!(h.balances(m).await, (FUNDS, 0));
}

#[tokio::test]
async fn a_lost_ack_books_the_order_with_its_hold_and_the_sweep_leaves_it() {
    let h = harness!(Mode::LoseAck);
    let m = h.member().await;

    let placed = h.buy(m).await;
    assert!(!placed.answered);
    assert_eq!(h.balances(m).await, (FUNDS - HOLD, HOLD));

    // the engine booked the stored command; the projector moves the order on
    h.settled().await;
    assert_eq!(h.status(m, placed.order.id).await.0, OrderStatus::New);

    h.clock
        .advance(TTL + PLACE_CLOCK_SKEW + Duration::from_secs(1));
    let swept = h
        .cases
        .sweep_pending_orders(Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(swept.released, 0);
    assert_eq!(h.status(m, placed.order.id).await.0, OrderStatus::New);
    assert_eq!(
        h.balances(m).await,
        (FUNDS - HOLD, HOLD),
        "a resting order keeps its hold"
    );
}

#[tokio::test]
async fn a_place_delivered_after_the_sweep_released_it_is_rejected_never_rested() {
    let h = harness!(Mode::Late);
    let m = h.member().await;

    let placed = h.buy(m).await;
    assert!(!placed.answered);
    assert_eq!(h.balances(m).await, (FUNDS - HOLD, HOLD));

    // past the deadline the sweep finds no stored command: it rejects and releases
    h.settled().await;
    h.clock
        .advance(TTL + PLACE_CLOCK_SKEW + Duration::from_secs(1));
    let swept = h
        .cases
        .sweep_pending_orders(Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(swept.released, 1);
    assert_eq!(h.balances(m).await, (FUNDS, 0), "the hold is released");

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
    assert_eq!(h.balances(m).await, (FUNDS, 0));
    let swept = h
        .cases
        .sweep_pending_orders(Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(swept.released, 0);
}

/// An index fixed at 100 USDT, always fresh.
struct SteadyIndex;

#[async_trait]
impl MmIndex for SteadyIndex {
    async fn latest(&self, _: &str) -> Result<Option<MmTick>, AppError> {
        Ok(Some(MmTick {
            price: Decimal::ONE_HUNDRED,
            at_ms: Utc::now().timestamp_millis(),
            degraded: false,
        }))
    }
}

#[tokio::test]
async fn the_bot_quotes_after_a_restart_and_stops_bidding_at_its_limit() {
    let h = harness!(Mode::Healthy);
    let maker = h.member().await;
    let d = |s: &str| Decimal::from_str(s).unwrap();

    let first_run = h.mm_bot(maker);
    let before = h.bids(maker, 2, &[]).await;
    // the process dies with its ladder resting
    first_run.abort();
    let _ = first_run.await;
    let old: Vec<i64> = before.iter().map(|(id, _)| *id).collect();

    let second_run = h.mm_bot(maker);
    let after = h.bids(maker, 2, &old).await;
    let mut sizes: Vec<Decimal> = after.iter().map(|(_, q)| *q).collect();
    sizes.sort();
    assert_eq!(sizes, [d("0.05"), d("0.1")], "bids add up to the limit");

    // a taker sells into both bids
    let taker = h.member().await;
    let base = h
        .cases
        .list_spot_markets()
        .await
        .unwrap()
        .into_iter()
        .find(|(m, _)| m.symbol == h.symbol)
        .expect("the market of the harness")
        .0
        .base_asset_id;
    h.fund(taker, base).await;
    h.cases
        .place_spot_order(PlaceSpotOrderInput {
            member_id: taker,
            symbol: h.symbol.clone(),
            request: OrderRequest {
                side: Side::Sell,
                order_type: OrderType::Limit,
                time_in_force: Some(TimeInForce::Ioc),
                price: Some(d("95")),
                quantity: Some(d("0.15")),
                quote_quantity: None,
            },
            client_order_id: None,
            idempotency_key: Uuid::now_v7().to_string(),
        })
        .await
        .unwrap();
    h.settled().await;
    // past MM_MAX_AGE_MS the ladder is replaced from the new position
    tokio::time::sleep(Duration::from_millis(9_500)).await;
    let open = h.open_orders(maker).await;
    assert!(
        open.iter().all(|(_, side, _)| side != "buy"),
        "the bot is at its limit and still bids: {open:?}"
    );
    second_run.abort();
}

/// A switch that reports `member` quoting `symbols`.
struct Switch {
    member: Uuid,
    symbols: Vec<String>,
}

#[async_trait]
impl MmControl for Switch {
    fn settings(&self) -> MmSettings {
        MmSettings {
            enabled: true,
            killed: false,
            member_id: Some(self.member),
            symbols: self.symbols.clone(),
        }
    }

    async fn set_killed(&self, _: bool) -> Result<(), AppError> {
        Ok(())
    }
}

#[tokio::test]
async fn the_bot_inventory_sums_its_fills_as_maker_and_taker() {
    let h = harness!(Mode::Healthy);
    let (bot, other) = (Uuid::now_v7(), Uuid::now_v7());
    // (maker, taker, taker side, quantity): the bot buys 1.5 and 0.25, sells 0.5 and 0.125
    let fills = [
        (other, bot, "buy", "1.5"),
        (bot, other, "sell", "0.25"),
        (other, bot, "sell", "0.5"),
        (bot, other, "buy", "0.125"),
    ];
    let mut tx = h.deps.db.begin().await.unwrap();
    for (i, (maker, taker, side, quantity)) in fills.into_iter().enumerate() {
        let n = i32::try_from(i).unwrap();
        let recorded = spot_infra::trade(
            &mut tx,
            &spot_infra::NewTrade {
                shard: i32::try_from(h.shard).unwrap(),
                seq: 1_000_000,
                event_index: n,
                symbol: &h.symbol,
                maker_order_id: -1,
                taker_order_id: -2,
                maker_member_id: maker,
                taker_member_id: taker,
                taker_side: side,
                price: "100".into(),
                quantity: quantity.into(),
                quote_quantity: "1".into(),
                maker_fee: "0".into(),
                maker_fee_asset_id: h.usdt,
                taker_fee: "0".into(),
                taker_fee_asset_id: h.usdt,
                now: h.clock.now(),
            },
        )
        .await
        .unwrap();
        assert!(recorded);
    }
    tx.commit().await.unwrap();

    let cases = UseCases::new(
        h.deps.db.clone(),
        h.deps.clock.clone(),
        h.deps.jobs.clone(),
        h.deps.events.clone(),
        Arc::new(SpotLedger::new(&h.deps)),
        Arc::new(SpotNotify::new(&h.deps)),
        Engine {
            matching: h.matching.clone(),
            depth: Arc::new(SpotDepth::new(MarketdataModule::new(&h.deps).depth())),
            shards: BTreeMap::from([(h.symbol.clone(), h.shard)]),
            max_inflight: 1_000,
            place_ttl: TTL,
        },
        h.deps.guards.clone(),
        Arc::new(SpotAssets::new(&h.deps)),
        Arc::new(SpotAudit::new(&h.deps)),
    )
    .with_mm_control(Arc::new(Switch {
        member: bot,
        symbols: vec!["NOFILLUSDT".into(), h.symbol.clone()],
    }));
    let inventory: Vec<(String, String)> = cases
        .admin_get_mm_bot()
        .await
        .unwrap()
        .inventory
        .into_iter()
        .map(|i| (i.symbol, i.net_base))
        .collect();
    assert_eq!(
        inventory,
        [
            ("NOFILLUSDT".to_owned(), "0".to_owned()),
            (h.symbol.clone(), "1.125".to_owned()),
        ]
    );
}
