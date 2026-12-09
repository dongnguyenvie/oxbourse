//! RSK-40 suites on Postgres (`TEST_DATABASE_URL`, a database migrated by `oxb_bin_cli migrate
//! up`; skipped when unset): the futures module's use cases, the real perp matching shard on the
//! memory event log and the real projector and ledger, end to end. Each test runs on its own
//! market, settle asset (so its own `insurance:<ASSET>` fund) and shard (so its own projection
//! cursor), so the suites run in parallel on one database.
//!
//! - FUT-13, RSK-2, RSK-4: fills settle positions, margins, fees and realized `PnL`; the symbol's
//!   `pnl` account is empty once flat; every account sums to what was deposited.
//! - RSK-24, RSK-25, RSK-21: a partial then a full liquidation fill settle into the fund.
//! - RSK-22, RSK-26: a fund shortfall pauses the market to reduce-only.
//! - RSK-31, RSK-34: a funding event is applied once, margin and ledger in one transaction.
//! - RSK-10, FUT-16: a leverage change re-holds the open orders.
//! - FUT-10: a position change cancels the resting reduce-only orders it leaves too large.
//! - FUT-20, MKD-12: the depth snapshot follows the book, best first, 20 levels a side.
//! - FUT-9, FUT-12, FUT-18: a conditional order is held `untriggered` with its margin, or refused.
//!
//! Integer money only: amounts are settle minor units (scale 6), 1 USDT = 1 000 000.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use oxb_app::Runtime;
use oxb_app::adapters::{
    FuturesAudit, FuturesBook, FuturesDepth, FuturesLedger, FuturesMatching, FuturesRisk,
};
use oxb_app::matching::{MemorySnapshotStore, ShardSettings, run_shard};
use oxb_infra_eventlog::Subject;
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Module;
use oxb_kernel_testkit::{Arg, exec, fetch_i64, fetch_string};
use oxb_mod_futures::app::{
    Engine, EntryKind, Feeds, FundingRateRow, Funds, FundsAccount, FundsEntry, FundsPosting,
    LedgerSide, Matching, PlaceFuturesOrderInput, SetFuturesLeverageInput, UseCases,
};
use oxb_mod_futures::domain::{
    EngineOrder, FundingApplication, FundingPayment, OrderKind, OrderRequest, OrderType, Side,
    TimeInForce, pnl_account,
};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{AccountKey, Book, Owner, SubBalance, WalletType};
use oxb_mod_marketdata::MarketdataModule;
use rust_decimal::Decimal;
use uuid::Uuid;

const USDT: i128 = 1_000_000;
const LIQ_BIT: u64 = 1 << 63;

/// The newest mark, set by the test (the risk service's mark log in production).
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
    db: Db,
    rt: Runtime,
    cases: Arc<UseCases>,
    funds: Arc<FuturesLedger>,
    matching: Arc<FuturesMatching>,
    feeds: Arc<TestFeeds>,
    symbol: String,
    code: String,
    asset: Uuid,
    shard: u32,
    deposited: i128,
    members: Vec<Uuid>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Drop for H {
    fn drop(&mut self) {
        for t in &self.tasks {
            t.abort();
        }
    }
}

fn hex8() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_uppercase()
}

async fn harness() -> Option<H> {
    harness_on(None).await
}

/// The harness on a market named `symbol` (a fresh one when `None`).
async fn harness_on(symbol: Option<String>) -> Option<H> {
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
    let db = rt.deps.db.clone();

    // a settle asset and a market of this test only
    let code = format!("T{}", hex8());
    let symbol = symbol.unwrap_or_else(|| format!("P{}PERP", &hex8()[..7]));
    let asset = Uuid::new_v4();
    exec(
        &db,
        "INSERT INTO assets (id, code, name, scale, enabled, updated_at) VALUES ($1::uuid, $2, $2, 6, true, now())",
        &[Arg::from(&asset.to_string()), Arg::from(&code)],
    )
    .await;
    exec(
        &db,
        "INSERT INTO futures_markets (symbol, base_code, settle_asset_id, settle_code, settle_scale, tick_size, step_size, min_notional) \
         VALUES ($1, 'BTC', $2::uuid, $3, 6, 0.1, 0.001, 5)",
        &[Arg::from(&symbol), Arg::from(&asset.to_string()), Arg::from(&code)],
    )
    .await;
    let shard = 1_000 + u32::try_from(Uuid::new_v4().as_u128() % 2_000_000_000).unwrap();

    let log = Arc::clone(&rt.deps.eventlog);
    let mut tasks = Vec::new();
    tasks.push(tokio::spawn(async move {
        let _ = run_shard(
            log,
            Arc::new(MemorySnapshotStore::new()),
            ShardSettings::perp(shard),
            std::future::pending(),
        )
        .await;
    }));
    let funds = Arc::new(FuturesLedger::new(&rt.deps));
    let matching = Arc::new(FuturesMatching::new(&rt.deps));
    let feeds = Arc::new(TestFeeds::default());
    let books = MarketdataModule::new(&rt.deps);
    let depth = Arc::new(FuturesDepth::new(books.depth()));
    for feed in books.background() {
        tasks.push(tokio::spawn(feed));
    }
    let cases = Arc::new(UseCases::new(
        db.clone(),
        rt.deps.clock.clone(),
        funds.clone(),
        Engine {
            matching: matching.clone(),
            shards: BTreeMap::from([(symbol.clone(), shard)]),
            max_inflight: 1_000,
            liq_fee_bps: 50,
        },
        Arc::new(FuturesRisk),
        feeds.clone(),
        Arc::new(FuturesAudit::new(&rt.deps)),
        Arc::new(FuturesBook::new(&rt.deps)),
        depth,
        rt.deps.realtime.clone(),
        rt.deps.guards.clone(),
    ));
    for p in cases.projectors() {
        tasks.push(tokio::spawn(p.run()));
    }
    Some(H {
        db,
        rt,
        cases,
        funds,
        matching,
        feeds,
        symbol,
        code,
        asset,
        shard,
        deposited: 0,
        members: Vec::new(),
        tasks,
    })
}

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

impl H {
    fn set_mark(&self, usdt: u64) {
        self.feeds
            .mark
            .lock()
            .unwrap()
            .insert(self.symbol.clone(), usdt * 10);
    }

    /// A member with `usdt` in the `available` of its futures wallet.
    async fn member(&mut self, usdt: i128) -> Uuid {
        let m = Uuid::new_v4();
        let mut tx = self.db.begin().await.unwrap();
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
                            amount: usdt * USDT,
                        },
                        FundsPosting {
                            account: FundsAccount::Available(m),
                            side: LedgerSide::Credit,
                            amount: usdt * USDT,
                        },
                    ],
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        self.deposited += usdt * USDT;
        self.members.push(m);
        m
    }

    async fn place(
        &self,
        member: Uuid,
        side: Side,
        price: &str,
        qty: &str,
        tif: TimeInForce,
        reduce_only: bool,
    ) -> Result<i64, AppError> {
        let placed = self
            .cases
            .place_futures_order(PlaceFuturesOrderInput {
                member_id: member,
                symbol: self.symbol.clone(),
                request: OrderRequest {
                    side,
                    order_type: OrderType::Limit,
                    time_in_force: Some(tif),
                    price: Some(dec(price)),
                    quantity: Some(dec(qty)),
                    reduce_only,
                    stop_price: None,
                    working_type: None,
                    close_position: false,
                    take_profit_price: None,
                    stop_loss_price: None,
                },
                client_order_id: None,
                idempotency_key: Uuid::new_v4().to_string(),
            })
            .await?;
        self.settle().await;
        Ok(placed.order.id)
    }

    /// What the risk service appends for a liquidation stage (RSK-24): `CancelAll` of the member,
    /// then an IOC close at `price` (the bankruptcy price, or a market close's cap).
    async fn liquidate(&self, seq: u64, member: Uuid, side: Side, price_usdt: u64, lots: u64) {
        self.matching
            .cancel_all(self.shard, &self.symbol, member)
            .await
            .unwrap();
        self.matching
            .place(
                self.shard,
                &self.symbol,
                &EngineOrder {
                    id: LIQ_BIT | seq,
                    member,
                    side,
                    kind: OrderKind::Limit {
                        ticks: price_usdt * 10,
                        lots,
                        tif: TimeInForce::Ioc,
                    },
                },
            )
            .await
            .unwrap();
        self.settle().await;
    }

    /// The depth once `ready` holds of it (the feed runs on its own task, so the snapshot trails
    /// the log by a moment).
    async fn snapshot_until(
        &self,
        ready: impl Fn(&oxb_mod_futures::app::GetFuturesDepth) -> bool,
    ) -> oxb_mod_futures::app::GetFuturesDepth {
        for _ in 0..400 {
            let d = self.cases.get_futures_depth(&self.symbol).await.unwrap();
            if ready(&d) {
                return d;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the depth feed did not catch up");
    }

    /// Waits until matching answered every command and the projector applied every record, and
    /// that holds for a moment (FUT-10 cancels are appended after a commit).
    async fn settle(&self) {
        let log = &self.rt.deps.eventlog;
        let cmd = Subject::cmd("perp", self.shard).unwrap();
        let evt = Subject::evt("perp", self.shard).unwrap();
        let mut stable = 0;
        for _ in 0..400 {
            let c = log.last_seq(&cmd).await.unwrap();
            let e = log.last_seq(&evt).await.unwrap();
            let cursor = fetch_i64(
                &self.db,
                "SELECT COALESCE(MAX(last_seq), 0)::bigint FROM futures_projection_cursors WHERE shard = $1::int",
                &[Arg::from(&self.shard.to_string())],
            )
            .await;
            if c == e && u64::try_from(cursor).unwrap() == e {
                stable += 1;
                if stable == 3 {
                    return;
                }
            } else {
                stable = 0;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the shard or the projector did not catch up");
    }

    /// (size lots, entry value, margin, realized) of `member`'s position.
    async fn position(&self, member: Uuid) -> (i64, i128, i128, i128) {
        let row = fetch_string(
            &self.db,
            "SELECT COALESCE((SELECT size_lots::text || ' ' || entry_value::text || ' ' || margin::text || ' ' || realized_pnl::text \
             FROM futures_positions WHERE member_id = $1::uuid AND symbol = $2), '0 0 0 0')",
            &[Arg::from(&member.to_string()), Arg::from(&self.symbol)],
        )
        .await;
        let v: Vec<&str> = row.split(' ').collect();
        (
            v[0].parse().unwrap(),
            v[1].parse().unwrap(),
            v[2].parse().unwrap(),
            v[3].parse().unwrap(),
        )
    }

    async fn order(&self, id: i64) -> (String, i128, i32) {
        let row = fetch_string(
            &self.db,
            "SELECT status || ' ' || (hold_amount - hold_taken)::text || ' ' || leverage::text FROM futures_orders WHERE id = $1::bigint",
            &[Arg::from(&id.to_string())],
        )
        .await;
        let v: Vec<&str> = row.split(' ').collect();
        (
            v[0].to_owned(),
            v[1].parse().unwrap(),
            v[2].parse().unwrap(),
        )
    }

    async fn market_status(&self) -> String {
        fetch_string(
            &self.db,
            "SELECT status::text FROM futures_markets WHERE symbol = $1",
            &[Arg::from(&self.symbol)],
        )
        .await
    }

    async fn available(&self, m: Uuid) -> i128 {
        let mut tx = self.db.begin().await.unwrap();
        let v = self.funds.available(&mut tx, m, self.asset).await.unwrap();
        tx.commit().await.unwrap();
        v
    }

    async fn locked(&self, m: Uuid) -> i128 {
        let ledger = Ledger::new(self.rt.deps.clock.clone());
        let mut tx = self.db.begin().await.unwrap();
        let id = ledger
            .account(
                &mut tx,
                &AccountKey {
                    owner: Owner::Member(m),
                    asset_id: self.asset,
                    book: Book::Real,
                    wallet_type: WalletType::Futures,
                    sub_balance: SubBalance::Locked,
                },
            )
            .await
            .unwrap();
        let b = ledger.balances(tx.conn(), &[id]).await.unwrap();
        tx.commit().await.unwrap();
        b.first().map_or(0, |b| b.balance.minor())
    }

    async fn system(&self, name: &str) -> i128 {
        let mut tx = self.db.begin().await.unwrap();
        let v = self
            .funds
            .system_balance(&mut tx, name, self.asset)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        v
    }

    async fn fund(&self) -> i128 {
        self.system(&format!("insurance:{}", self.code)).await
    }

    async fn pnl(&self) -> i128 {
        self.system(&pnl_account(&self.symbol)).await
    }

    async fn fees(&self) -> i128 {
        self.system("fees").await
    }

    /// Σ member available + locked: what the members hold of the deposits.
    async fn members_total(&self) -> i128 {
        let mut t = 0;
        for m in &self.members {
            t += self.available(*m).await + self.locked(*m).await;
        }
        t
    }

    async fn entries(&self, kind: &str, like: &str) -> i64 {
        fetch_i64(
            &self.db,
            "SELECT COUNT(*)::bigint FROM ledger_entries WHERE kind::text = $1 AND idempotency_key LIKE $2",
            &[Arg::from(kind), Arg::from(like)],
        )
        .await
    }

    /// A long of 1 BTC at 50 000 for `long` against a short of `short` (10×, both makers fund 5 000).
    async fn open_pair(&self, long: Uuid, short: Uuid) {
        self.set_mark(50_000);
        self.place(short, Side::Sell, "50000", "1", TimeInForce::Gtc, false)
            .await
            .unwrap();
        self.place(long, Side::Buy, "50000", "1", TimeInForce::Gtc, false)
            .await
            .unwrap();
        assert_eq!(self.position(long).await.0, 1_000);
        assert_eq!(self.position(short).await.0, -1_000);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fills_settle_pnl_fees_and_margins_and_conserve() {
    let Some(mut h) = harness().await else { return };
    let a = h.member(100_000).await;
    let b = h.member(100_000).await;
    h.open_pair(a, b).await;

    // A (taker): hold 5 000 + 25 taken; margin 5 000, fee 25 (5 bps)
    assert_eq!(h.position(a).await, (1_000, 50_000 * USDT, 5_000 * USDT, 0));
    assert_eq!(h.available(a).await, 94_975 * USDT);
    assert_eq!(h.locked(a).await, 5_000 * USDT);
    // B (maker): fee 10 (2 bps), the rest of its hold released when the order is done
    assert_eq!(
        h.position(b).await,
        (-1_000, 50_000 * USDT, 5_000 * USDT, 0)
    );
    assert_eq!(h.available(b).await, 94_990 * USDT);
    assert_eq!(h.fees().await, 35 * USDT);

    // close at 51 000: A +1 000, B −1 000
    h.place(b, Side::Buy, "51000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Sell, "51000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await, (0, 0, 0, 1_000 * USDT));
    assert_eq!(h.position(b).await, (0, 0, 0, -1_000 * USDT));
    assert_eq!(h.available(a).await, 100_949_500_000);
    assert_eq!(h.available(b).await, 98_979_800_000);
    assert_eq!((h.locked(a).await, h.locked(b).await), (0, 0));
    assert_eq!(h.fees().await, 70_700_000);
    assert_eq!(
        h.pnl().await,
        0,
        "RSK-4: the symbol's pnl account is empty once flat"
    );
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await,
        h.deposited
    );
    let trades = fetch_i64(
        &h.db,
        "SELECT COUNT(*)::bigint FROM futures_trades WHERE symbol = $1",
        &[Arg::from(&h.symbol)],
    )
    .await;
    assert_eq!(trades, 2);
    assert_eq!(
        h.entries("trade", &format!("perp:{}:%", h.shard)).await,
        4,
        "one trade entry per fill side"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn liquidation_partial_then_full_settles_into_the_fund() {
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.open_pair(a, b).await;
    let a_available = h.available(a).await;

    // liquidity under the bankruptcy price 45 000 is better: bids at 46 000 and 45 500
    h.set_mark(46_000);
    h.place(c, Side::Buy, "46000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();

    // partial: half at the bankruptcy price, fills at 46 000 (RSK-24, RSK-25)
    h.liquidate(1, a, Side::Sell, 45_000, 500).await;
    // loss 2 000 and fee 11.5 from the margin; no liquidation fee; the rest stays
    assert_eq!(
        h.position(a).await,
        (500, 25_000 * USDT, 2_988_500_000, -2_000 * USDT)
    );
    assert_eq!(h.fund().await, 0);
    assert_eq!(h.locked(a).await, 2_988_500_000);
    assert_eq!(
        h.entries(
            "liquidation",
            &format!("liquidation:{}:{}:%", h.symbol, h.shard)
        )
        .await,
        1
    );
    let negative = fetch_i64(
        &h.db,
        "SELECT COUNT(*)::bigint FROM futures_trades WHERE symbol = $1 AND taker_order_id < 0",
        &[Arg::from(&h.symbol)],
    )
    .await;
    assert_eq!(
        negative, 1,
        "a liquidation id is stored as its two's complement (FUT-13)"
    );

    // full: the rest at the bankruptcy price, fills at 45 500
    h.place(c, Side::Buy, "45500", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.liquidate(2, a, Side::Sell, 45_000, 500).await;
    // loss 2 250, fee 11.375, liquidation fee 113.75, remainder 613.375 → fund 727.125
    assert_eq!(h.position(a).await, (0, 0, 0, -4_250 * USDT));
    assert_eq!(h.fund().await, 727_125_000);
    assert_eq!(h.locked(a).await, 0);
    assert_eq!(
        h.available(a).await,
        a_available,
        "a liquidation never touches available"
    );
    assert_eq!(h.market_status().await, "trading");
    assert_eq!(
        h.entries(
            "liquidation",
            &format!("liquidation:{}:{}:%", h.symbol, h.shard)
        )
        .await,
        2
    );
    // conservation: what the members hold + fees + fund + the pnl of the positions still open
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fund_shortfall_pauses_the_market_to_reduce_only() {
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.open_pair(a, b).await;
    h.set_mark(46_000);
    h.place(c, Side::Buy, "44000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();

    // a market close fills at 44 000, past the bankruptcy price: loss 6 000 > margin 5 000
    h.liquidate(1, a, Side::Sell, 44_000, 1_000).await;
    assert_eq!(h.position(a).await.0, 0);
    // the fund covers 1 000 of loss and the 22 fee it held none of (RSK-26)
    assert_eq!(h.fund().await, -1_022 * USDT);
    assert_eq!(h.market_status().await, "reduce_only", "RSK-22");
    // an order that may open → MARKET_REDUCE_ONLY; a reduce-only one is taken
    let d = h.member(100_000).await;
    let err = h
        .place(d, Side::Buy, "46000", "0.1", TimeInForce::Gtc, false)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "MARKET_REDUCE_ONLY");
    h.place(b, Side::Buy, "46000", "0.1", TimeInForce::Gtc, true)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_member_loss_beyond_margin_covered_by_an_empty_fund_pauses_the_market() {
    // FUT-13: a realized loss past the whole margin is paid by the fund; RSK-22: if the fund
    // cannot cover a loss, v1 pauses the symbol and alerts staff
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.cases
        .set_futures_leverage(SetFuturesLeverageInput {
            member_id: a,
            symbol: h.symbol.clone(),
            leverage: 20,
            idempotency_key: Uuid::new_v4().to_string(),
        })
        .await
        .unwrap();
    h.open_pair(a, b).await;
    assert_eq!(h.position(a).await.2, 2_500 * USDT);
    h.set_mark(48_000);
    h.place(c, Side::Buy, "47000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    // A closes at 47 000: loss 3 000, margin 2 500, the fund (empty) pays 500
    h.place(a, Side::Sell, "47000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await.0, 0);
    assert!(h.fund().await < 0, "the fund covered the loss below zero");
    assert_eq!(
        h.market_status().await,
        "reduce_only",
        "RSK-22 on a fund shortfall"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn funding_is_applied_once_margin_and_ledger_together() {
    let Some(mut h) = harness().await else { return };
    let (a, b, c, d) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.open_pair(a, b).await;
    let d_before = h.available(d).await;
    let t = 28_800_000;
    let event = |time: i64, payments: Vec<FundingPayment>| FundingApplication {
        symbol: h.symbol.clone(),
        funding_time: time,
        payments,
    };
    let pay = |member, long, usdt: i128| FundingPayment {
        member,
        long,
        amount: usdt * USDT,
    };
    let first = event(
        t,
        vec![
            pay(a, true, -5), // the long pays from its margin
            pay(b, false, 5), // the short receives into its margin
            pay(c, true, -3), // a payer that closed since pays nothing
            pay(d, false, 2), // a receiver that closed since is paid into available
        ],
    );
    assert!(h.cases.apply_funding(&first).await.unwrap());
    assert_eq!(h.position(a).await.2, 4_995 * USDT);
    assert_eq!(h.position(b).await.2, 5_005 * USDT);
    assert_eq!(
        h.locked(a).await,
        4_995 * USDT,
        "the margin never moves without its entry"
    );
    assert_eq!(h.locked(b).await, 5_005 * USDT);
    assert_eq!(h.available(d).await, d_before + 2 * USDT);
    assert_eq!(h.fund().await, -2 * USDT);
    let key = format!("funding:{}:{t}:%", h.symbol);
    assert_eq!(h.entries("funding", &key).await, 3);

    // once per (symbol, funding time): a replay changes nothing
    assert!(!h.cases.apply_funding(&first).await.unwrap());
    assert_eq!(h.position(a).await.2, 4_995 * USDT);
    assert_eq!(h.entries("funding", &key).await, 3);

    // two appliers at once: one applies
    let second = event(2 * t, vec![pay(a, true, -1), pay(b, false, 1)]);
    let (x, y) = tokio::join!(
        h.cases.apply_funding(&second),
        h.cases.apply_funding(&second)
    );
    assert_eq!(u8::from(x.unwrap()) + u8::from(y.unwrap()), 1);
    assert_eq!(h.position(a).await.2, 4_994 * USDT);

    // a payer pays at most its margin; the fund covers the rest of the receiver's due
    let third = event(3 * t, vec![pay(a, true, -10_000), pay(b, false, 10_000)]);
    assert!(h.cases.apply_funding(&third).await.unwrap());
    assert_eq!(h.position(a).await.2, 0);
    assert_eq!(h.position(b).await.2, 15_006 * USDT);
    // fund: −2, then ±1, then +4 994 from A and −10 000 to B
    assert_eq!(h.fund().await, -5_008 * USDT);
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_leverage_change_re_holds_the_open_orders() {
    let Some(mut h) = harness().await else { return };
    let a = h.member(20_000).await;
    let b = h.member(100_000).await;
    h.set_mark(50_000);
    let id = h
        .place(a, Side::Buy, "49000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    // 10×: 4 900 + 24.5
    assert_eq!(h.order(id).await, ("new".into(), 4_924_500_000, 10));
    assert_eq!(h.available(a).await, 15_075_500_000);
    let set = |lev: u32| SetFuturesLeverageInput {
        member_id: a,
        symbol: h.symbol.clone(),
        leverage: lev,
        idempotency_key: Uuid::new_v4().to_string(),
    };
    // 5×: 9 800 + 24.5, in the same transaction
    h.cases.set_futures_leverage(set(5)).await.unwrap();
    assert_eq!(h.order(id).await, ("new".into(), 9_824_500_000, 5));
    assert_eq!(h.available(a).await, 10_175_500_000);
    // 1×: 49 024.5 > free collateral → INSUFFICIENT_MARGIN, nothing changes
    let err = h.cases.set_futures_leverage(set(1)).await.unwrap_err();
    assert_eq!(err.code(), "INSUFFICIENT_MARGIN");
    assert_eq!(h.order(id).await, ("new".into(), 9_824_500_000, 5));
    assert_eq!(h.available(a).await, 10_175_500_000);
    assert_eq!(h.locked(a).await, 9_824_500_000);
    // 20×: 2 450 + 24.5; the fill takes the order's new leverage
    h.cases.set_futures_leverage(set(20)).await.unwrap();
    assert_eq!(h.order(id).await, ("new".into(), 2_474_500_000, 20));
    h.place(b, Side::Sell, "49000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await.2, 2_450 * USDT);
    // A rested, so it filled as the maker: fee 9.8, the hold's 14.7 left released
    assert_eq!(h.available(a).await, 17_540_200_000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_position_change_cancels_the_reduce_only_excess() {
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.open_pair(a, b).await;
    let ro1 = h
        .place(a, Side::Sell, "54000", "0.3", TimeInForce::Gtc, true)
        .await
        .unwrap();
    let ro2 = h
        .place(a, Side::Sell, "54500", "0.4", TimeInForce::Gtc, true)
        .await
        .unwrap();
    assert_eq!(h.order(ro1).await.0, "new");
    assert_eq!(h.order(ro2).await.0, "new");
    // A sells 0.5: the position is 0.5; 0.3 fits (oldest first), 0.4 is past it (FUT-10)
    h.place(c, Side::Buy, "50000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Sell, "50000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.settle().await;
    assert_eq!(h.position(a).await.0, 500);
    assert_eq!(h.order(ro1).await.0, "new");
    assert_eq!(h.order(ro2).await.0, "canceled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_market_with_a_twenty_character_symbol_settles() {
    // FUT-11: a perp symbol is A-Z0-9, up to 20 characters; its fills post against pnl:<SYMBOL>
    let symbol = format!("L{}USDTPERP", &hex8()[..7])
        .chars()
        .take(20)
        .collect::<String>();
    assert!(symbol.len() > 12 && symbol.len() <= 20);
    let Some(mut h) = harness_on(Some(symbol)).await else {
        return;
    };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.open_pair(a, b).await;
    // the close realizes PnL against pnl:<SYMBOL>
    h.place(b, Side::Buy, "51000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Sell, "51000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await, (0, 0, 0, 1_000 * USDT));
    assert_eq!(h.pnl().await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_depth_snapshot_follows_the_book() {
    // FUT-20, MKD-12: bids and asks best first as (price in ticks, lots), 20 levels a side, with
    // a lastUpdateId that moves with the book; an unknown symbol is refused.
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(1_000_000).await, h.member(1_000_000).await);
    h.set_mark(50_000);
    assert_eq!(
        h.cases
            .get_futures_depth("NOPEPERP")
            .await
            .unwrap_err()
            .code(),
        "UNKNOWN_SYMBOL"
    );
    let empty = h.cases.get_futures_depth(&h.symbol).await.unwrap();
    assert_eq!(
        (empty.last_update_id, empty.bids.len(), empty.asks.len()),
        (0, 0, 0)
    );

    for (side, price, qty) in [
        (Side::Buy, "49000", "1"),
        (Side::Buy, "49500", "0.5"),
        (Side::Sell, "51000", "2"),
        (Side::Sell, "50500", "0.25"),
    ] {
        let m = if side == Side::Buy { a } else { b };
        h.place(m, side, price, qty, TimeInForce::Gtc, false)
            .await
            .unwrap();
    }
    let d = h
        .snapshot_until(|d| d.bids.len() == 2 && d.asks.len() == 2)
        .await;
    assert_eq!(d.bids, vec![(495_000, 500), (490_000, 1_000)]);
    assert_eq!(d.asks, vec![(505_000, 250), (510_000, 2_000)]);
    let first = d.last_update_id;
    // a second order at a held level adds to it, and the id moves on
    h.place(a, Side::Buy, "49500", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    let d = h
        .snapshot_until(|d| {
            d.bids
                .first()
                .is_some_and(|l| l.1 == 1_000 && l.0 == 495_000)
        })
        .await;
    assert_eq!(d.bids[0], (495_000, 1_000));
    assert!(d.last_update_id > first);
    // 22 more levels: only the best 20 a side
    for i in 0..22_u32 {
        let price = format!("{}", 48_000 + i * 10);
        h.place(a, Side::Buy, &price, "0.001", TimeInForce::Gtc, false)
            .await
            .unwrap();
    }
    let d = h
        .snapshot_until(|d| d.bids.len() == 20 && d.bids.last().is_some_and(|l| l.0 == 480_400))
        .await;
    assert_eq!(d.bids.len(), 20);
    assert_eq!(d.bids[0].0, 495_000);
    assert!(d.bids.windows(2).all(|w| w[0].0 > w[1].0));
    assert_eq!(d.asks.len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn conditional_orders_are_held_untriggered_with_their_margin_or_refused() {
    // FUT-9, FUT-12, FUT-18: a stop order is held `untriggered` with a margin hold and never
    // reaches the book; one whose stop is already reached, and a stop price missing or a TP/SL on a flat position are refused, and a repeated key returns the same order.
    let Some(mut h) = harness().await else { return };
    let a = h.member(20_000).await;
    h.set_mark(50_000);
    let stop = |order_type: OrderType, side: Side, stop_price: Option<&str>| {
        let (price, tif) = if order_type == OrderType::StopLimit {
            (Some(dec("51500")), Some(TimeInForce::Gtc))
        } else {
            (None, None)
        };
        PlaceFuturesOrderInput {
            member_id: a,
            symbol: h.symbol.clone(),
            request: OrderRequest {
                side,
                order_type,
                time_in_force: tif,
                price,
                quantity: Some(dec("1")),
                reduce_only: false,
                stop_price: stop_price.map(dec),
                working_type: None,
                close_position: false,
                take_profit_price: None,
                stop_loss_price: None,
            },
            client_order_id: None,
            idempotency_key: Uuid::new_v4().to_string(),
        }
    };
    // a buy stop at or below the mark would fire at once
    let err = h
        .cases
        .place_futures_order(stop(OrderType::StopMarket, Side::Buy, Some("49000")))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "WOULD_IMMEDIATELY_TRIGGER");
    assert_eq!(h.available(a).await, 20_000 * USDT);
    // above the mark it is held: untriggered, margin on hold, nothing on the engine's book
    let input = stop(OrderType::StopLimit, Side::Buy, Some("51000"));
    let placed = h.cases.place_futures_order(input.clone()).await.unwrap();
    assert!(placed.answered);
    let id = placed.order.id;
    h.settle().await;
    let (status, hold, _) = h.order(id).await;
    assert_eq!(status, "untriggered");
    assert!(hold > 0);
    assert_eq!(h.available(a).await + h.locked(a).await, 20_000 * USDT);
    assert!(h.locked(a).await >= hold);
    let d = h.cases.get_futures_depth(&h.symbol).await.unwrap();
    assert!(d.bids.is_empty() && d.asks.is_empty());
    // the same key again: the same order, not a second hold
    let again = h.cases.place_futures_order(input).await.unwrap();
    assert_eq!(again.order.id, id);
    assert_eq!(h.locked(a).await, hold);
    // a stop, stop-limit, take-profit or stop-loss order without a stop price is a validation
    // error on stopPrice, before any price lookup
    for order_type in [
        OrderType::StopMarket,
        OrderType::StopLimit,
        OrderType::TakeProfit,
        OrderType::StopLoss,
    ] {
        let err = h
            .cases
            .place_futures_order(stop(order_type, Side::Sell, None))
            .await
            .unwrap_err();
        assert_eq!(err.code(), "VALIDATION_FAILED", "{order_type:?}");
    }
    // a take-profit on a flat position closes nothing
    let err = h
        .cases
        .place_futures_order(stop(OrderType::TakeProfit, Side::Sell, Some("60000")))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "REDUCE_ONLY_REJECTED");
}
