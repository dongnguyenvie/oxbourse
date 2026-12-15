//! RSK-40 suites on Postgres (`TEST_DATABASE_URL`, a database migrated by `oxb_bin_cli migrate
//! up`; skipped when unset): the futures module's use cases, the real perp matching shard on the
//! memory event log and the real projector and ledger, end to end. Each test runs on its own
//! market, settle asset (so its own `insurance:<ASSET>` fund) and shard (so its own projection
//! cursor), so the suites run in parallel on one database.
//!
//! - FUT-13, RSK-2, RSK-4: fills settle positions, margins, fees and realized `PnL`; the symbol's
//!   `pnl` account is empty once flat; every account sums to what was deposited.
//! - RSK-24, RSK-25, RSK-21: a partial then a full liquidation fill settle into the fund.
//! - RSK-22 v2, RSK-52: a market close the fund cannot cover is deleveraged instead: the ranked
//!   opposite positions (one-way, hedge sides, cross) are reduced at the bankruptcy price, each
//!   reduction a fill of order id 0 kept out of the klines; a queue shorter than the size leaves
//!   the rest for the next decision; a decision is applied once.
//! - RSK-51: the margin type is locked by positions and orders; a cross position's losses past its
//!   margin are paid from `available` before the fund.
//! - RSK-50: the tier table drives admission, leverage and maintenance margin.
//! - RSK-53: hedge mode opens and closes each side; TP/SL close their side.
//! - XAP-36: the compat `marginType`, `positionRisk`, `leverageBracket` and `userTrades`.
//! - RSK-31, RSK-34: a funding event is applied once, margin and ledger in one transaction.
//! - RSK-10, FUT-16: a leverage change re-holds the open orders.
//! - FUT-10: a position change cancels the resting reduce-only orders it leaves too large.
//! - FUT-20, MKD-12: the depth snapshot follows the book, best first, 20 levels a side.
//! - FUT-9, FUT-12, FUT-18: a conditional order is held `untriggered` with its margin, or refused.
//! - RSK-28, RSK-25: a liquidation close stored twice settles once, neither side of the copy.
//! - FUT-21: the projector locks positions before orders; a margin type change waits for a hedge
//!   order on a flat side. FUT-22: a maker met by a replayed close keeps the size the book took.
//! - RSK-7, FUT-13, FUT-19: an order whose position changed is cancelled when its hold no longer
//!   covers its opening lots; a fired order is sized to what its hold covers.
//! - FUT-10, RSK-53: a fired reduce-only order counts the working ones; FUT-8: an OCO sibling
//!   expires only when its partner fired; XAP-2: a repeat compares TP/SL and the position side.
//!
//! Integer money only: amounts are settle minor units (scale 6), 1 USDT = 1 000 000.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use oxb_app::Runtime;
use oxb_app::adapters::{FuturesBook, FuturesDepth, FuturesLedger, FuturesMatching};
use oxb_infra_eventlog::Subject;
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_core::paging::PageInput;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Module;
use oxb_kernel_testkit::{Arg, exec, fetch_i64, fetch_string};
use oxb_mod_futures::app::EngineRisk as FuturesRisk;
use oxb_mod_futures::app::{
    AdjustFuturesMarginInput, ApiPrincipal, Engine, EntryKind, Feeds, FundingRateRow, Funds,
    FundsAccount, FundsEntry, FundsPosting, KeyRequest, LedgerSide, MarginChange, Matching,
    PlaceFuturesOrderInput, SetFuturesLeverageInput, SetFuturesMarginTypeInput,
    SetFuturesPositionModeInput, SignedRequest, Signer, UseCases,
};
use oxb_mod_futures::domain::{
    AdlExecution, AdlLeg, EngineOrder, FundingApplication, FundingPayment, MarginType, OrderKind,
    OrderRequest, OrderType, PositionSide, Side, TimeInForce, TriggerDecision, TriggerExpiry,
    TriggerTick, WorkingType, pnl_account,
};
use oxb_mod_futures::{FuturesModule, Providers};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger::domain::jobs::ReconcilePayload;
use oxb_mod_ledger_port::{AccountKey, Book, Owner, SubBalance, WalletType};
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_spot::app::matching_service::{MemorySnapshotStore, ShardSettings, run_shard};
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
    let symbol = symbol.unwrap_or_else(|| format!("P{}PERP", &hex8()[..7]));
    let shard = 1_000 + u32::try_from(Uuid::new_v4().as_u128() % 2_000_000_000).unwrap();
    // the marketdata feeds follow the shards of ENGINE_SHARDS (MKD-20)
    let shards = format!("{symbol}={shard}");
    let cfg = Config::from_vars(&Vars::from_pairs([
        ("DATABASE_URL", url.as_str()),
        ("ENGINE_SHARDS", shards.as_str()),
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
    let db = rt.deps.db.clone();

    // a settle asset and a market of this test only
    let code = format!("T{}", hex8());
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
            place_ttl: Duration::from_secs(30),
        },
        Arc::new(FuturesRisk),
        feeds.clone(),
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
                    deadline_ms: None,
                },
            )
            .await
            .unwrap();
        self.settle().await;
    }

    /// [`Self::liquidate`] stored again under another message id: the copy an append retried
    /// past the log's duplicate window adds (EXC-21, RSK-28).
    async fn liquidate_copy(&self, seq: u64, member: Uuid, side: Side, price_usdt: u64, lots: u64) {
        self.matching
            .place_as(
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
                    deadline_ms: None,
                },
                &format!("test:liq-copy:{seq}"),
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

    /// What the risk service decides for an ADL (RSK-52) at mark sequence `seq`: the bankrupt
    /// position of `bankrupt` (its whole size) closed at `price_usdt` against `reductions`
    /// (member, side, planned lots), in queue order.
    async fn adl(
        &self,
        seq: u64,
        bankrupt: (Uuid, PositionSide),
        price_usdt: u64,
        reductions: &[(Uuid, PositionSide, u64)],
    ) -> AdlExecution {
        let size = self.position_on(bankrupt.0, bankrupt.1).await.0;
        AdlExecution {
            id: AdlExecution::id_of(&self.symbol, seq, bankrupt.0, bankrupt.1),
            symbol: self.symbol.clone(),
            long: size > 0,
            bankrupt: AdlLeg {
                member: bankrupt.0,
                side: bankrupt.1,
                lots: size.unsigned_abs(),
            },
            ticks: price_usdt * 10,
            reductions: reductions
                .iter()
                .map(|(member, side, lots)| AdlLeg {
                    member: *member,
                    side: *side,
                    lots: *lots,
                })
                .collect(),
        }
    }

    /// (size lots, entry value, margin, realized) of `member`'s position of `side` (RSK-53).
    async fn position_on(&self, member: Uuid, side: PositionSide) -> (i64, i128, i128, i128) {
        let row = fetch_string(
            &self.db,
            "SELECT COALESCE((SELECT size_lots::text || ' ' || entry_value::text || ' ' || margin::text || ' ' || realized_pnl::text \
             FROM futures_positions WHERE member_id = $1::uuid AND symbol = $2 AND position_side = $3), '0 0 0 0')",
            &[
                Arg::from(&member.to_string()),
                Arg::from(&self.symbol),
                Arg::from(side.as_str()),
            ],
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

    /// A limit order of `member` on `position_side` (RSK-53: `None` in one-way mode).
    async fn place_on(
        &self,
        member: Uuid,
        side: Side,
        price: &str,
        qty: &str,
        position_side: Option<PositionSide>,
    ) -> Result<oxb_mod_futures::app::FuturesOrder, AppError> {
        let placed = self
            .cases
            .place_futures_order_on(
                PlaceFuturesOrderInput {
                    member_id: member,
                    symbol: self.symbol.clone(),
                    request: OrderRequest {
                        side,
                        order_type: OrderType::Limit,
                        time_in_force: Some(TimeInForce::Gtc),
                        price: Some(dec(price)),
                        quantity: Some(dec(qty)),
                        reduce_only: false,
                        stop_price: None,
                        working_type: None,
                        close_position: false,
                        take_profit_price: None,
                        stop_loss_price: None,
                    },
                    client_order_id: None,
                    idempotency_key: Uuid::new_v4().to_string(),
                },
                position_side,
            )
            .await?;
        self.settle().await;
        Ok(placed.order)
    }

    async fn set_hedge(&self, member: Uuid, dual: bool) -> Result<(), AppError> {
        self.cases
            .set_futures_position_mode(SetFuturesPositionModeInput {
                member_id: member,
                dual_side_position: dual,
            })
            .await
            .map(|_| ())
    }

    async fn set_margin_type(&self, member: Uuid, margin_type: MarginType) -> Result<(), AppError> {
        self.cases
            .set_futures_margin_type(SetFuturesMarginTypeInput {
                member_id: member,
                symbol: self.symbol.clone(),
                margin_type,
            })
            .await
            .map(|_| ())
    }

    async fn set_leverage(&self, member: Uuid, leverage: u32) -> Result<(), AppError> {
        self.cases
            .set_futures_leverage(SetFuturesLeverageInput {
                member_id: member,
                symbol: self.symbol.clone(),
                leverage,
                idempotency_key: Uuid::new_v4().to_string(),
            })
            .await
            .map(|_| ())
    }

    /// The seeded BTC tier table of RSK-50 on this test's market (bracket rows replace the
    /// default 20× / 0.5 %).
    async fn seed_btc_brackets(&self) {
        for (n, cap, lev, mmr) in [
            (1, Some(50_000), 20, 50),
            (2, Some(250_000), 10, 100),
            (3, Some(1_000_000), 5, 250),
            (4, Some(5_000_000), 3, 500),
            (5, None, 2, 1_000),
        ] {
            exec(
                &self.db,
                "INSERT INTO futures_market_brackets (symbol, bracket, notional_cap, max_leverage, mmr_bps) \
                 VALUES ($1, $2::smallint, NULLIF($3, '')::numeric, $4::int, $5::int)",
                &[
                    Arg::from(&self.symbol),
                    Arg::from(&n.to_string()),
                    Arg::from(&cap.map_or_else(String::new, |c: i128| (c * USDT).to_string())),
                    Arg::from(&lev.to_string()),
                    Arg::from(&mmr.to_string()),
                ],
            )
            .await;
        }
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
async fn a_liquidation_close_stored_twice_settles_once() {
    // RSK-28, RSK-25: the same close stored twice (an append retried past the log's duplicate
    // window) runs twice in the engine; the projector applies a liquidation order once
    // (`futures_liquidation_orders`), so the copy settles neither its liquidation side nor the
    // maker it met, even once the member holds a new position: positions and ledger balance
    let Some(mut h) = harness().await else { return };
    let (a, b, c, d) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.open_pair(a, b).await;
    h.set_mark(46_000);
    h.place(c, Side::Buy, "46000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.liquidate(1, a, Side::Sell, 45_000, 1_000).await;
    assert_eq!(h.position(a).await.0, 0);
    assert_eq!(h.position(c).await.0, 1_000);
    let key = format!("liquidation:{}:{}:%", h.symbol, h.shard);
    assert_eq!(h.entries("liquidation", &key).await, 1);
    // A opens a new long against D
    h.place(d, Side::Sell, "46000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Buy, "46000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    let a_open = h.position(a).await;
    assert_eq!(a_open.0, 500);
    let c_before = h.position(c).await;
    let fund = h.fund().await;
    let trades = |h: &H| {
        let db = h.db.clone();
        let symbol = h.symbol.clone();
        async move {
            fetch_i64(
                &db,
                "SELECT COUNT(*)::bigint FROM futures_trades WHERE symbol = $1",
                &[Arg::from(&symbol)],
            )
            .await
        }
    };
    let trades_before = trades(&h).await;

    // the same close stored again (same order id) meets C's new bid in the engine
    let bid = h
        .place(c, Side::Buy, "46000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.liquidate_copy(1, a, Side::Sell, 45_000, 1_000).await;
    assert_eq!(h.order(bid).await.0, "filled", "the engine ran the copy");
    assert_eq!(
        h.position(a).await,
        a_open,
        "A's new position is not closed"
    );
    assert_eq!(h.position(c).await, c_before, "C is not booked alone");
    assert_eq!(trades(&h).await, trades_before);
    assert_eq!(h.entries("liquidation", &key).await, 1);
    assert_eq!(h.fund().await, fund);
    let mut net = 0;
    for m in [a, b, c, d] {
        net += h.position(m).await.0;
    }
    assert_eq!(net, 0, "every position has its counterparty");
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_bankrupt_position_the_fund_cannot_cover_is_deleveraged() {
    // RSK-22 v2, RSK-52: the market close of A's long would cost the empty fund 1 000 at 44 000;
    // instead B's short, first in the queue, is reduced at A's bankruptcy price 45 000. No fee,
    // no book; the symbol keeps trading.
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.open_pair(a, b).await;
    let (a_available, b_available) = (h.available(a).await, h.available(b).await);
    h.set_mark(44_000);
    let adl = h
        .adl(
            7,
            (a, PositionSide::Both),
            45_000,
            &[(b, PositionSide::Both, 1_000)],
        )
        .await;
    let applied = h.cases.apply_adl(&adl).await.unwrap().unwrap();
    assert_eq!((applied.lots, applied.shortfall), (1_000, 0));
    // A loses its whole margin, B gains it; neither pays a fee, the fund is untouched
    assert_eq!(h.position(a).await, (0, 0, 0, -5_000 * USDT));
    assert_eq!(h.position(b).await, (0, 0, 0, 5_000 * USDT));
    assert_eq!((h.locked(a).await, h.locked(b).await), (0, 0));
    assert_eq!(h.available(a).await, a_available);
    assert_eq!(h.available(b).await, b_available + 10_000 * USDT);
    assert_eq!(h.fund().await, 0);
    assert_eq!(h.pnl().await, 0);
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await,
        h.deposited
    );
    assert_eq!(
        h.market_status().await,
        "trading",
        "v2: no reduce-only pause"
    );
    // one trade entry for B, one liquidation entry for A, each keyed `<id>:<member>:<side>`
    assert_eq!(h.entries("trade", &format!("{}:{b}:both", adl.id)).await, 1);
    assert_eq!(
        h.entries("liquidation", &format!("{}:{a}:both", adl.id))
            .await,
        1
    );
    // the reduction is a fill: order ids 0, no engine sequence, B the maker, at 45 000
    let row = fetch_string(
        &h.db,
        "SELECT maker_member_id::text || ' ' || taker_member_id::text || ' ' || maker_order_id::text \
         || ' ' || taker_order_id::text || ' ' || price::text || ' ' || maker_fee::text || ' ' || \
         taker_fee::text || ' ' || maker_position_side || ' ' || (shard IS NULL)::text \
         FROM futures_trades WHERE adl_key = $1",
        &[Arg::from(&format!("{}:{b}:both", adl.id))],
    )
    .await;
    let v: Vec<&str> = row.split(' ').collect();
    assert_eq!(
        (v[0], v[1]),
        (b.to_string().as_str(), a.to_string().as_str())
    );
    assert_eq!((v[2], v[3]), ("0", "0"));
    assert_eq!(dec(v[4]), dec("45000"));
    assert_eq!((dec(v[5]), dec(v[6])), (Decimal::ZERO, Decimal::ZERO));
    assert_eq!((v[7], v[8]), ("both", "true"));
    // the members see it in their trades (FUT-14), each from its side
    let page = |m| {
        let cases = Arc::clone(&h.cases);
        let symbol = h.symbol.clone();
        async move {
            cases
                .list_futures_my_trades(
                    m,
                    Some(&symbol),
                    &PageInput {
                        first: 10,
                        after: None,
                    },
                )
                .await
                .unwrap()
                .data
        }
    };
    let b_trades = page(b).await;
    assert_eq!(b_trades.len(), 2);
    let t = &b_trades[0];
    assert_eq!((t.order_id, t.side.as_str(), t.is_maker), (0, "buy", true));
    assert_eq!(dec(&t.realized_pnl), dec("5000"));
    assert_eq!(dec(&t.fee), Decimal::ZERO);
    let a_trades = page(a).await;
    assert_eq!(
        (a_trades[0].order_id, a_trades[0].side.as_str()),
        (0, "sell")
    );
    assert_eq!(dec(&a_trades[0].realized_pnl), dec("-5000"));
    // klines leave it out: the one candle is the opening trade at 50 000
    let candles = oxb_mod_futures::app::data::candles(&h.cases, &h.symbol, 60, None, None, 10)
        .await
        .unwrap();
    assert_eq!(candles.iter().map(|c| c.trades).sum::<i64>(), 1);
    assert!(candles.iter().all(|c| dec(&c.low) == dec("50000")));
    // applied once: the same decision again changes nothing
    assert!(h.cases.apply_adl(&adl).await.unwrap().is_none());
    assert_eq!(h.position(b).await, (0, 0, 0, 5_000 * USDT));
    assert_eq!(
        fetch_i64(
            &h.db,
            "SELECT COUNT(*)::bigint FROM futures_trades WHERE symbol = $1",
            &[Arg::from(&h.symbol)],
        )
        .await,
        2
    );
    // the market takes an order that opens
    let d = h.member(100_000).await;
    h.place(d, Side::Buy, "44000", "0.1", TimeInForce::Gtc, false)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_member_loss_beyond_margin_covered_by_an_empty_fund_posts_below_zero() {
    // FUT-13: a realized loss past the whole margin of an isolated position is paid by the fund;
    // RSK-22 v2: a cover the fund does not hold posts below zero and alerts staff, and the symbol
    // keeps its status (v1 paused it to reduce-only)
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
    assert_eq!(h.market_status().await, "trading", "RSK-22 v2: no pause");
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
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
        due: usdt.abs() * USDT,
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

// ---------------------------------------------------------------------------------------------
// Futures v2 (OXB-10): ADL, cross margin, hedge mode, risk tiers, the compat surface
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_adl_queue_shorter_than_the_size_leaves_the_rest_for_the_next_tick() {
    // RSK-52: the plan takes B's 0.4; A keeps 0.6 and the episode goes on; the next decision takes
    // C's 0.6 and skips B, flat since; a third finds A flat and closes nothing
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.set_mark(50_000);
    h.place(b, Side::Sell, "50000", "0.4", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(c, Side::Sell, "50000", "0.6", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Buy, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.set_mark(44_000);
    let both = PositionSide::Both;
    let first = h.adl(1, (a, both), 45_000, &[(b, both, 400)]).await;
    let applied = h.cases.apply_adl(&first).await.unwrap().unwrap();
    assert_eq!(applied.lots, 400);
    // a partial close at the bankruptcy price: 0.4 × 5 000 from the margin, no liquidation fee
    assert_eq!(
        h.position(a).await,
        (600, 30_000 * USDT, 3_000 * USDT, -2_000 * USDT)
    );
    assert_eq!(h.position(b).await, (0, 0, 0, 2_000 * USDT));
    // the next decision (the bankruptcy price of what is left is still 45 000)
    let second = h
        .adl(2, (a, both), 45_000, &[(b, both, 400), (c, both, 1_000)])
        .await;
    assert_eq!(second.bankrupt.lots, 600);
    let applied = h.cases.apply_adl(&second).await.unwrap().unwrap();
    assert_eq!(applied.lots, 600, "B is flat: C gives what is left");
    assert_eq!(h.position(a).await, (0, 0, 0, -5_000 * USDT));
    assert_eq!(h.position(c).await, (0, 0, 0, 3_000 * USDT));
    assert_eq!(h.locked(a).await, 0);
    assert_eq!(
        h.entries("trade", &format!("{}:{b}:both", second.id)).await,
        0
    );
    // a decision on a position that closed since closes nothing
    let third = AdlExecution {
        id: AdlExecution::id_of(&h.symbol, 3, a, both),
        bankrupt: AdlLeg {
            lots: 600,
            ..second.bankrupt
        },
        ..second.clone()
    };
    assert_eq!(h.cases.apply_adl(&third).await.unwrap().unwrap().lots, 0);
    assert_eq!(h.fund().await, 0);
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_adl_reduces_a_hedge_short_side_and_leaves_its_long() {
    // RSK-52, RSK-53: a one-way long against the short side of a hedge member; the fill carries
    // each position side (FUT-14)
    let Some(mut h) = harness().await else { return };
    let (a, c, d) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.set_hedge(c, true).await.unwrap();
    h.set_mark(50_000);
    h.place(d, Side::Sell, "50000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place_on(c, Side::Buy, "50000", "0.5", Some(PositionSide::Long))
        .await
        .unwrap();
    h.place_on(c, Side::Sell, "50000", "1", Some(PositionSide::Short))
        .await
        .unwrap();
    h.place(a, Side::Buy, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position_on(c, PositionSide::Short).await.0, -1_000);
    assert_eq!(h.position_on(c, PositionSide::Long).await.0, 500);
    let long_before = h.position_on(c, PositionSide::Long).await;
    h.set_mark(44_000);
    let adl = h
        .adl(
            4,
            (a, PositionSide::Both),
            45_000,
            &[(c, PositionSide::Short, 1_000)],
        )
        .await;
    assert_eq!(h.cases.apply_adl(&adl).await.unwrap().unwrap().lots, 1_000);
    assert_eq!(
        h.position_on(c, PositionSide::Short).await,
        (0, 0, 0, 5_000 * USDT)
    );
    assert_eq!(h.position_on(c, PositionSide::Long).await, long_before);
    assert_eq!(h.position(a).await.0, 0);
    let sides = fetch_string(
        &h.db,
        "SELECT maker_position_side || ' ' || taker_position_side FROM futures_trades WHERE adl_key = $1",
        &[Arg::from(&format!("{}:{c}:short", adl.id))],
    )
    .await;
    assert_eq!(sides, "short both");
    let trades = h
        .cases
        .list_futures_my_trades(
            c,
            Some(&h.symbol),
            &PageInput {
                first: 1,
                after: None,
            },
        )
        .await
        .unwrap()
        .data;
    assert_eq!(trades[0].position_side, PositionSide::Short);
    assert_eq!(trades[0].order_id, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cross_bankrupt_pays_from_its_wallet_before_the_fund() {
    // RSK-51, RSK-52: A's cross long is backed by its 975 available, so its bankruptcy price is
    // that of 5 975 of margin: 44 025; the ADL takes the margin then the wallet, not the fund
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(6_000).await, h.member(100_000).await);
    h.set_margin_type(a, MarginType::Cross).await.unwrap();
    h.open_pair(a, b).await;
    assert_eq!(h.available(a).await, 975 * USDT);
    let b_available = h.available(b).await;
    h.set_mark(43_000);
    let adl = h
        .adl(
            9,
            (a, PositionSide::Both),
            44_025,
            &[(b, PositionSide::Both, 1_000)],
        )
        .await;
    let applied = h.cases.apply_adl(&adl).await.unwrap().unwrap();
    assert_eq!((applied.lots, applied.shortfall), (1_000, 0));
    assert_eq!(h.position(a).await, (0, 0, 0, -5_975 * USDT));
    assert_eq!((h.available(a).await, h.locked(a).await), (0, 0));
    assert_eq!(h.position(b).await, (0, 0, 0, 5_975 * USDT));
    assert_eq!(h.available(b).await, b_available + 10_975 * USDT);
    assert_eq!(h.fund().await, 0);
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cross_funding_payer_pays_past_its_margin_from_available() {
    // RSK-34, RSK-51: the event pays at most the margin, but a cross payer owes the whole due:
    // the margin pays 5 000, its available the other 500; the fund covers nothing
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(6_000).await, h.member(100_000).await);
    h.set_margin_type(a, MarginType::Cross).await.unwrap();
    h.open_pair(a, b).await;
    assert_eq!(h.position(a).await.2, 5_000 * USDT);
    assert_eq!(h.available(a).await, 975 * USDT);
    let event = FundingApplication {
        symbol: h.symbol.clone(),
        funding_time: 28_800_000,
        payments: vec![FundingPayment {
            member: a,
            long: true,
            amount: -5_000 * USDT,
            due: 5_500 * USDT,
        }],
    };
    assert!(h.cases.apply_funding(&event).await.unwrap());
    assert_eq!(h.position(a).await.2, 0);
    assert_eq!(h.locked(a).await, 0);
    assert_eq!(h.available(a).await, 475 * USDT);
    assert_eq!(h.fund().await, 5_500 * USDT);
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cross_loss_past_the_margin_drains_available_before_the_fund() {
    // RSK-51, FUT-13: a member fill's loss and fee past a cross position's margin are paid from
    // available; the fund is not touched
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.set_margin_type(a, MarginType::Cross).await.unwrap();
    h.set_leverage(a, 20).await.unwrap();
    h.open_pair(a, b).await;
    assert_eq!(h.position(a).await.2, 2_500 * USDT);
    let before = h.available(a).await;
    assert_eq!(before, 97_475 * USDT);
    h.set_mark(48_000);
    h.place(c, Side::Buy, "47000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    // A closes at 47 000: loss 3 000 (2 500 margin + 500 available), fee 23.5 from available
    h.place(a, Side::Sell, "47000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await, (0, 0, 0, -3_000 * USDT));
    assert_eq!(h.available(a).await, before - 523_500_000);
    assert_eq!(h.locked(a).await, 0);
    assert_eq!(h.fund().await, 0, "the wallet paid before the fund");
    assert_eq!(h.market_status().await, "trading");
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn risk_tiers_drive_admission_maintenance_and_the_market_table() {
    // RSK-50: the brackets of the market; an order or a leverage past the tier of the notional
    // is LEVERAGE_TOO_HIGH; a position grown into bracket 2 takes its MMR
    let Some(mut h) = harness().await else { return };
    h.seed_btc_brackets().await;
    let (a, b) = (h.member(1_000_000).await, h.member(1_000_000).await);
    h.set_mark(50_000);
    let market = h
        .cases
        .list_futures_markets()
        .await
        .unwrap()
        .into_iter()
        .find(|m| m.symbol == h.symbol)
        .unwrap();
    assert_eq!(market.brackets.len(), 5);
    let second = &market.brackets[1];
    assert_eq!(
        (second.bracket, second.max_leverage, second.mmr_bps),
        (2, 10, 100)
    );
    assert_eq!(dec(&second.notional_floor), dec("50000"));
    assert_eq!(second.notional_cap.as_deref().map(dec), Some(dec("250000")));
    assert_eq!(dec(&second.maintenance_amount), dec("250"));
    assert_eq!(market.brackets[4].notional_cap, None);
    assert_eq!(dec(&market.brackets[4].maintenance_amount), dec("279000"));

    // 20×: 1 BTC (50 000) is the top of bracket 1; 1.001 is past it
    h.set_leverage(a, 20).await.unwrap();
    let err = h
        .place(a, Side::Buy, "50000", "1.001", TimeInForce::Gtc, false)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "LEVERAGE_TOO_HIGH");
    h.place(b, Side::Sell, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Buy, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    // an add past the bracket at 20×
    let err = h
        .place(a, Side::Buy, "50000", "0.001", TimeInForce::Gtc, false)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "LEVERAGE_TOO_HIGH");
    // down to 10×, the position grows to 3 BTC (150 000): bracket 2, MM 1 500 − 250
    h.set_leverage(a, 10).await.unwrap();
    assert_eq!(h.position(a).await.2, 5_000 * USDT, "topped up to 10×");
    h.place(b, Side::Sell, "50000", "2", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Buy, "50000", "2", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await.0, 3_000);
    let p = h
        .cases
        .list_futures_positions(a, Some(&h.symbol))
        .await
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(p.maintenance_margin.as_deref().map(dec), Some(dec("1250")));
    // 20× is no longer allowed on 150 000, the position as it is
    let err = h.set_leverage(a, 20).await.unwrap_err();
    assert_eq!(err.code(), "LEVERAGE_TOO_HIGH");
    // 10× reaches 250 000: 2 BTC more is taken, 2.001 is not
    let err = h
        .place(a, Side::Buy, "50000", "2.001", TimeInForce::Gtc, false)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "LEVERAGE_TOO_HIGH");
    h.place(a, Side::Buy, "49000", "2", TimeInForce::Gtc, false)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_margin_type_is_per_symbol_and_locked_by_positions_and_orders() {
    // RSK-51, FUT-14
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    let kind = |m| {
        let cases = Arc::clone(&h.cases);
        let symbol = h.symbol.clone();
        async move {
            cases
                .get_futures_margin_type(m, &symbol)
                .await
                .unwrap()
                .margin_type
        }
    };
    assert_eq!(kind(a).await, MarginType::Isolated);
    h.set_margin_type(a, MarginType::Cross).await.unwrap();
    h.set_margin_type(a, MarginType::Cross).await.unwrap();
    assert_eq!(kind(a).await, MarginType::Cross);
    // an open order locks it
    h.set_mark(50_000);
    h.place(c, Side::Buy, "49000", "0.1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    let err = h.set_margin_type(c, MarginType::Cross).await.unwrap_err();
    assert_eq!(err.code(), "MARGIN_TYPE_LOCKED");
    // a position locks it; a cross position shows no liquidation price and takes no margin change
    h.open_pair(a, b).await;
    let err = h
        .set_margin_type(a, MarginType::Isolated)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "MARGIN_TYPE_LOCKED");
    let pa = h
        .cases
        .list_futures_positions(a, Some(&h.symbol))
        .await
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(pa.margin_type, "CROSS");
    assert_eq!(pa.liquidation_price, None);
    let pb = h
        .cases
        .list_futures_positions(b, Some(&h.symbol))
        .await
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(pb.margin_type, "ISOLATED");
    assert!(pb.liquidation_price.is_some());
    let err = h
        .cases
        .adjust_futures_margin(AdjustFuturesMarginInput {
            member_id: a,
            symbol: h.symbol.clone(),
            change: MarginChange::Add,
            amount: dec("10"),
            idempotency_key: Uuid::new_v4().to_string(),
            position_side: None,
        })
        .await
        .unwrap_err();
    assert_eq!(err.code(), "MARGIN_TYPE_CROSS");
    // the ADL quintile: at 51 000 A's long is the whole long queue (5), B's short is out (0)
    h.set_mark(51_000);
    let quintile = |m| {
        let cases = Arc::clone(&h.cases);
        let symbol = h.symbol.clone();
        async move {
            cases
                .list_futures_positions(m, Some(&symbol))
                .await
                .unwrap()
                .pop()
                .unwrap()
                .adl_quintile
        }
    };
    assert_eq!((quintile(a).await, quintile(b).await), (5, 0));
    h.set_mark(49_000);
    assert_eq!((quintile(a).await, quintile(b).await), (0, 5));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_admin_positions_show_each_members_margin_type() {
    // XAD-32, RSK-51: staff see a cross position as cross, with no liquidation price of its own
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.set_margin_type(a, MarginType::Cross).await.unwrap();
    h.open_pair(a, b).await;
    let rows = h
        .cases
        .admin_futures_positions(
            Some(&h.symbol),
            &PageInput {
                first: 10,
                after: None,
            },
        )
        .await
        .unwrap()
        .data;
    let of = |m| &rows.iter().find(|r| r.member_id == m).unwrap().position;
    assert_eq!(of(a).margin_type, "CROSS");
    assert_eq!(of(a).liquidation_price, None);
    assert_eq!(of(b).margin_type, "ISOLATED");
    assert!(of(b).liquidation_price.is_some());
}

/// A conditional order of `member` closing `side` (FUT-3, FUT-8, RSK-53).
fn take_profit(h: &H, member: Uuid, side: Side, stop: &str) -> PlaceFuturesOrderInput {
    PlaceFuturesOrderInput {
        member_id: member,
        symbol: h.symbol.clone(),
        request: OrderRequest {
            side,
            order_type: OrderType::TakeProfit,
            time_in_force: None,
            price: None,
            quantity: None,
            reduce_only: false,
            stop_price: Some(dec(stop)),
            working_type: None,
            close_position: true,
            take_profit_price: None,
            stop_loss_price: None,
        },
        client_order_id: None,
        idempotency_key: Uuid::new_v4().to_string(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hedge_mode_opens_and_closes_each_side() {
    // RSK-53, FUT-4, FUT-18
    let Some(mut h) = harness().await else { return };
    let (a, b, c, d) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.set_mark(50_000);
    // a change with an open order is refused; the mode the member is in is a no-op
    h.place(d, Side::Buy, "49000", "0.1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(
        h.set_hedge(d, true).await.unwrap_err().code(),
        "VALIDATION_FAILED"
    );
    h.set_hedge(a, false).await.unwrap();
    h.set_hedge(a, true).await.unwrap();
    h.set_hedge(a, true).await.unwrap();
    assert!(
        h.cases
            .get_futures_position_mode(a)
            .await
            .unwrap()
            .dual_side_position
    );
    // hedge mode needs LONG or SHORT
    for side in [None, Some(PositionSide::Both)] {
        let err = h
            .place_on(a, Side::Buy, "50000", "1", side)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "VALIDATION_FAILED", "{side:?}");
    }
    // one-way mode refuses LONG
    let err = h
        .place_on(b, Side::Sell, "50000", "1", Some(PositionSide::Long))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_FAILED");
    // BUY LONG 1 and SELL SHORT 0.5: two positions of one member on one symbol
    h.place(b, Side::Sell, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place_on(a, Side::Buy, "50000", "1", Some(PositionSide::Long))
        .await
        .unwrap();
    h.place(c, Side::Buy, "50000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place_on(a, Side::Sell, "50000", "0.5", Some(PositionSide::Short))
        .await
        .unwrap();
    assert_eq!(
        h.position_on(a, PositionSide::Long).await,
        (1_000, 50_000 * USDT, 5_000 * USDT, 0)
    );
    assert_eq!(
        h.position_on(a, PositionSide::Short).await,
        (-500, 25_000 * USDT, 2_500 * USDT, 0)
    );
    let positions = h
        .cases
        .list_futures_positions(a, Some(&h.symbol))
        .await
        .unwrap();
    let mut sides: Vec<_> = positions.iter().map(|p| p.position_side).collect();
    sides.sort_by_key(|s| s.as_str());
    assert_eq!(sides, vec![PositionSide::Long, PositionSide::Short]);
    // a mode change with a position is refused
    assert_eq!(
        h.set_hedge(a, false).await.unwrap_err().code(),
        "VALIDATION_FAILED"
    );
    // SELL LONG 2 closes the long side only: reduce-only, resized to its 1 BTC
    let close = h
        .place_on(a, Side::Sell, "51000", "2", Some(PositionSide::Long))
        .await
        .unwrap();
    assert!(close.reduce_only);
    assert_eq!(dec(&close.quantity), dec("1"));
    assert_eq!(close.position_side, PositionSide::Long);
    // BUY SHORT closes the short side; once it is flat a close is refused
    h.place(d, Side::Sell, "50000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place_on(a, Side::Buy, "50000", "0.5", Some(PositionSide::Short))
        .await
        .unwrap();
    assert_eq!(h.position_on(a, PositionSide::Short).await.0, 0);
    assert_eq!(h.position_on(a, PositionSide::Long).await.0, 1_000);
    let err = h
        .place_on(a, Side::Buy, "50000", "0.1", Some(PositionSide::Short))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "REDUCE_ONLY_REJECTED");
    // TP/SL in hedge mode: a take-profit closing the long side is held untriggered on that side;
    // one closing the flat short side is refused
    let tp = h
        .cases
        .place_futures_order_on(
            take_profit(&h, a, Side::Sell, "52000"),
            Some(PositionSide::Long),
        )
        .await
        .unwrap();
    assert_eq!(h.order(tp.order.id).await.0, "untriggered");
    assert_eq!(tp.order.position_side, PositionSide::Long);
    let err = h
        .cases
        .place_futures_order_on(
            take_profit(&h, a, Side::Buy, "48000"),
            Some(PositionSide::Short),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code(), "REDUCE_ONLY_REJECTED");
    // the trigger rows carry their side for the risk service's per-side books
    let books = h.cases.trigger_orders(&h.symbol).await.unwrap();
    let mine: Vec<_> = books
        .iter()
        .filter(|o| o.member == a)
        .map(|o| (o.id, o.position_side))
        .collect();
    assert_eq!(
        mine,
        vec![(u64::try_from(tp.order.id).unwrap(), PositionSide::Long)]
    );
}

/// The API key header of the compat calls (`oxb_mod_apikeys_port::HEADER_API_KEY`).
const HEADER_API_KEY: &str = "x-oxb-apikey";

/// Accepts every signed compat call for the member whose id is the API key (XAP-7 is the
/// signer's; these tests are about the answers).
struct TestSigner;

#[async_trait]
impl Signer for TestSigner {
    async fn verify(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError> {
        Ok(principal(&req.api_key))
    }

    async fn verify_key(&self, req: &KeyRequest) -> Result<ApiPrincipal, AppError> {
        Ok(principal(&req.api_key))
    }
}

fn principal(api_key: &str) -> ApiPrincipal {
    ApiPrincipal {
        key_id: Uuid::nil(),
        member_id: Uuid::parse_str(api_key).unwrap(),
        scopes: vec![ApiKeyScope::Read, ApiKeyScope::Trade],
    }
}

/// A signed compat call of `member`: `(status, body)`.
async fn compat(
    router: &axum::Router,
    member: Uuid,
    method: &str,
    path: &str,
    params: &str,
) -> (u16, serde_json::Value) {
    use tower::ServiceExt;
    let query = format!("{params}&timestamp=1&signature=test");
    let req = axum::http::Request::builder()
        .method(method)
        .header(HEADER_API_KEY, member.to_string());
    let req = if method == "GET" {
        req.uri(format!("{path}?{query}"))
            .body(axum::body::Body::empty())
    } else {
        req.uri(path)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(axum::body::Body::from(query))
    }
    .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_compat_api_speaks_futures_v2() {
    // XAP-36: marginType CROSSED, positionRisk marginType / adlQuantile, leverageBracket from the
    // tiers (RSK-50), userTrades with the positionSide of each fill (ADL reductions included)
    let Some(mut h) = harness().await else { return };
    h.seed_btc_brackets().await;
    let module = FuturesModule::new(
        &h.rt.deps,
        Providers {
            funds: h.funds.clone(),
            matching: h.matching.clone(),
            risk: Arc::new(FuturesRisk),
            feeds: h.feeds.clone(),
            book: Arc::new(FuturesBook::new(&h.rt.deps)),
            signer: Arc::new(TestSigner),
            depth: Arc::new(FuturesDepth::new(MarketdataModule::new(&h.rt.deps).depth())),
        },
    );
    let router = module.extra_router().unwrap();
    let (a, b, c, d) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    let sym = format!("symbol={}", h.symbol);

    // marginType: CROSSED sets cross; the type the member has answers the same
    for _ in 0..2 {
        let (status, body) = compat(
            &router,
            a,
            "POST",
            "/fapi/v1/marginType",
            &format!("{sym}&marginType=CROSSED"),
        )
        .await;
        assert_eq!(status, 200, "{body}");
    }
    assert_eq!(
        h.cases
            .get_futures_margin_type(a, &h.symbol)
            .await
            .unwrap()
            .margin_type,
        MarginType::Cross
    );
    h.open_pair(a, b).await;
    // a change with a position: -4048
    let (status, body) = compat(
        &router,
        b,
        "POST",
        "/fapi/v1/marginType",
        &format!("{sym}&marginType=CROSSED"),
    )
    .await;
    assert_eq!(
        (status, body["code"].as_i64()),
        (400, Some(-4048)),
        "{body}"
    );

    // positionRisk at 51 000: A cross and first in the long queue, B isolated and out of it
    h.set_mark(51_000);
    let (status, body) = compat(&router, a, "GET", "/fapi/v1/positionRisk", &sym).await;
    assert_eq!(status, 200, "{body}");
    let p = &body[0];
    assert_eq!(p["marginType"], "cross");
    assert_eq!(dec(p["isolatedMargin"].as_str().unwrap()), Decimal::ZERO);
    assert_eq!(p["positionSide"], "BOTH");
    assert_eq!(p["adlQuantile"], 5);
    assert_eq!(dec(p["positionAmt"].as_str().unwrap()), dec("1"));
    // 10× on the seeded table: the cap of bracket 2
    assert_eq!(dec(p["maxNotionalValue"].as_str().unwrap()), dec("250000"));
    let (_, body) = compat(&router, b, "GET", "/fapi/v1/positionRisk", &sym).await;
    let p = &body[0];
    assert_eq!(p["marginType"], "isolated");
    assert_eq!(dec(p["isolatedMargin"].as_str().unwrap()), dec("5000"));
    assert_eq!(p["adlQuantile"], 0);
    assert_eq!(dec(p["positionAmt"].as_str().unwrap()), dec("-1"));

    // leverageBracket: the tier table
    let (status, body) = compat(&router, a, "GET", "/fapi/v1/leverageBracket", &sym).await;
    assert_eq!(status, 200, "{body}");
    let brackets = body[0]["brackets"].as_array().unwrap();
    assert_eq!(brackets.len(), 5);
    assert_eq!(brackets[1]["bracket"], 2);
    assert_eq!(brackets[1]["initialLeverage"], 10);
    assert_eq!(brackets[1]["notionalFloor"].as_f64(), Some(50_000.0));
    assert_eq!(brackets[1]["notionalCap"].as_f64(), Some(250_000.0));
    assert_eq!(brackets[1]["cum"].as_f64(), Some(250.0));
    assert_eq!(
        dec(brackets[1]["maintMarginRatio"].as_str().unwrap()),
        dec("0.01")
    );
    assert_eq!(brackets[4]["notionalCap"], 9_007_199_254_740_991_i64);

    // userTrades: a hedge fill prints its side; an ADL reduction prints order id 0
    h.set_hedge(c, true).await.unwrap();
    h.place(d, Side::Sell, "51000", "0.1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place_on(c, Side::Buy, "51000", "0.1", Some(PositionSide::Long))
        .await
        .unwrap();
    let (_, body) = compat(&router, c, "GET", "/fapi/v1/userTrades", &sym).await;
    assert_eq!(body[0]["positionSide"], "LONG", "{body}");
    // B's short is bankrupt at 56 000; A's long, first in the queue, takes it at 55 000
    h.set_mark(56_000);
    let adl = h
        .adl(
            3,
            (b, PositionSide::Both),
            55_000,
            &[(a, PositionSide::Both, 1_000)],
        )
        .await;
    assert_eq!(h.cases.apply_adl(&adl).await.unwrap().unwrap().lots, 1_000);
    let (_, body) = compat(&router, a, "GET", "/fapi/v1/userTrades", &sym).await;
    let trades = body.as_array().unwrap();
    let last = trades.last().unwrap();
    assert_eq!(last["orderId"], 0, "{body}");
    assert_eq!(last["side"], "SELL");
    assert_eq!(last["positionSide"], "BOTH");
    assert_eq!(dec(last["realizedPnl"].as_str().unwrap()), dec("5000"));
    assert_eq!(dec(last["commission"].as_str().unwrap()), Decimal::ZERO);
}

/// A conditional order of `member` (FUT-3, FUT-18): `quantity` (None: `closePosition`), stop
/// price, limit price (a `STOP_LIMIT`), reduce-only, the price it watches, its key.
#[allow(clippy::too_many_arguments)]
fn conditional(
    h: &H,
    member: Uuid,
    (order_type, side): (OrderType, Side),
    quantity: Option<&str>,
    stop: &str,
    limit: Option<&str>,
    reduce_only: bool,
    working: WorkingType,
) -> PlaceFuturesOrderInput {
    PlaceFuturesOrderInput {
        member_id: member,
        symbol: h.symbol.clone(),
        request: OrderRequest {
            side,
            order_type,
            time_in_force: limit.map(|_| TimeInForce::Gtc),
            price: limit.map(dec),
            quantity: quantity.map(dec),
            reduce_only,
            stop_price: Some(dec(stop)),
            working_type: Some(working),
            close_position: quantity.is_none(),
            take_profit_price: None,
            stop_loss_price: None,
        },
        client_order_id: None,
        idempotency_key: Uuid::new_v4().to_string(),
    }
}

/// (status, reject reason, quantity) of order `id`.
async fn order_detail(h: &H, id: i64) -> (String, String, Decimal) {
    let row = fetch_string(
        &h.db,
        "SELECT status || ' ' || COALESCE(reject_reason, '-') || ' ' || quantity::text \
         FROM futures_orders WHERE id = $1::bigint",
        &[Arg::from(&id.to_string())],
    )
    .await;
    let v: Vec<&str> = row.split(' ').collect();
    (v[0].to_owned(), v[1].to_owned(), dec(v[2]))
}

fn tick(working_type: WorkingType, usdt: u64, seq: u64) -> TriggerTick {
    TriggerTick {
        working_type,
        ticks: usdt * 10,
        seq,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_order_whose_position_closed_is_cancelled_past_its_hold() {
    // RSK-7, FUT-13: A's buy of 1.5 against its short of 1 holds the margin of 0.5; once the
    // short is closed by another order it would open 1.5 on that hold: it is cancelled
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.open_pair(b, a).await;
    let resting = h
        .place(a, Side::Buy, "49000", "1.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.order(resting).await.0, "new");
    h.place(c, Side::Sell, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Buy, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.settle().await;
    assert_eq!(h.position(a).await.0, 0);
    assert_eq!(h.order(resting).await.0, "canceled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fired_order_is_sized_to_what_its_hold_covers() {
    // RSK-7, FUT-19: A's stop buy of 1.5 against its short of 1 holds the margin of 0.5; the
    // short closed before it fires, so it fires at the lots its hold covers, not 1.5
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.open_pair(b, a).await;
    let stop = h
        .cases
        .place_futures_order(conditional(
            &h,
            a,
            (OrderType::StopMarket, Side::Buy),
            Some("1.5"),
            "51000",
            None,
            false,
            WorkingType::Mark,
        ))
        .await
        .unwrap()
        .order
        .id;
    h.place(c, Side::Sell, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Buy, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await.0, 0);
    h.cases
        .apply_triggers(
            &h.symbol,
            tick(WorkingType::Mark, 51_000, 1),
            &[TriggerDecision::Fire {
                id: u64::try_from(stop).unwrap(),
                lots: 1_500,
            }],
        )
        .await
        .unwrap();
    h.settle().await;
    let (_, _, quantity) = order_detail(&h, stop).await;
    assert!(
        quantity >= dec("0.5") && quantity < dec("0.51"),
        "fired at {quantity}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_reduce_only_fire_counts_the_first() {
    // FUT-10, RSK-53: A's long of 1 has a mark stop-limit and a last-price stop of 1 each; the
    // mark one fires and rests; the last-price one, fired on another pass, finds the position
    // taken by it and expires instead of flipping the position
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.open_pair(a, b).await;
    let place = |input| {
        let cases = Arc::clone(&h.cases);
        async move {
            cases
                .place_futures_order(input)
                .await
                .map_err(|e| e.code().to_owned())
                .unwrap()
                .order
                .id
        }
    };
    let mark = place(conditional(
        &h,
        a,
        (OrderType::StopLimit, Side::Sell),
        Some("1"),
        "49000",
        Some("50500"),
        true,
        WorkingType::Mark,
    ))
    .await;
    let last = place(conditional(
        &h,
        a,
        (OrderType::StopMarket, Side::Sell),
        Some("1"),
        "49000",
        None,
        true,
        WorkingType::Last,
    ))
    .await;
    let fire = |id: i64| TriggerDecision::Fire {
        id: u64::try_from(id).unwrap(),
        lots: 1_000,
    };
    h.cases
        .apply_triggers(&h.symbol, tick(WorkingType::Mark, 49_000, 1), &[fire(mark)])
        .await
        .unwrap();
    h.settle().await;
    assert_eq!(order_detail(&h, mark).await.0, "new", "it rests at 50 500");
    h.cases
        .apply_triggers(&h.symbol, tick(WorkingType::Last, 49_000, 2), &[fire(last)])
        .await
        .unwrap();
    h.settle().await;
    let (status, reason, _) = order_detail(&h, last).await;
    assert_eq!(
        (status.as_str(), reason.as_str()),
        ("expired", "reduce_only")
    );
    assert_eq!(h.position(a).await.0, 1_000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_oco_sibling_stays_when_its_partner_did_not_fire() {
    // FUT-8: the member cancelled the take-profit just before a tick fired it; the fire is
    // skipped and the stop-loss of the group stays
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.open_pair(a, b).await;
    let mut ids = Vec::new();
    for (order_type, stop) in [
        (OrderType::TakeProfit, "55000"),
        (OrderType::StopLoss, "45000"),
    ] {
        let input = conditional(
            &h,
            a,
            (order_type, Side::Sell),
            None,
            stop,
            None,
            false,
            WorkingType::Mark,
        );
        ids.push(h.cases.place_futures_order(input).await.unwrap().order.id);
    }
    let (tp, sl) = (ids[0], ids[1]);
    h.cases.cancel_futures_order(a, tp).await.unwrap();
    h.cases
        .apply_triggers(
            &h.symbol,
            tick(WorkingType::Mark, 55_000, 1),
            &[
                TriggerDecision::Fire {
                    id: u64::try_from(tp).unwrap(),
                    lots: 1_000,
                },
                TriggerDecision::Expire {
                    id: u64::try_from(sl).unwrap(),
                    reason: TriggerExpiry::Oco,
                },
            ],
        )
        .await
        .unwrap();
    assert_eq!(order_detail(&h, tp).await.0, "canceled");
    assert_eq!(order_detail(&h, sl).await.0, "untriggered");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_repeat_with_other_tp_sl_or_position_side_conflicts() {
    // XAP-2: a repeated key with another take-profit or another position side is
    // IDEMPOTENCY_CONFLICT, not the first result
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.set_mark(50_000);
    let mut input = PlaceFuturesOrderInput {
        member_id: a,
        symbol: h.symbol.clone(),
        request: OrderRequest {
            side: Side::Buy,
            order_type: OrderType::Limit,
            time_in_force: Some(TimeInForce::Gtc),
            price: Some(dec("49000")),
            quantity: Some(dec("1")),
            reduce_only: false,
            stop_price: None,
            working_type: None,
            close_position: false,
            take_profit_price: Some(dec("55000")),
            stop_loss_price: Some(dec("45000")),
        },
        client_order_id: None,
        idempotency_key: Uuid::new_v4().to_string(),
    };
    let first = h.cases.place_futures_order(input.clone()).await.unwrap();
    let again = h.cases.place_futures_order(input.clone()).await.unwrap();
    assert_eq!(again.order.id, first.order.id);
    input.request.take_profit_price = Some(dec("56000"));
    assert_eq!(
        h.cases
            .place_futures_order(input.clone())
            .await
            .unwrap_err()
            .code(),
        "IDEMPOTENCY_CONFLICT"
    );
    input.request.take_profit_price = None;
    assert_eq!(
        h.cases.place_futures_order(input).await.unwrap_err().code(),
        "IDEMPOTENCY_CONFLICT"
    );

    // a margin change repeated on the other side of a hedge member
    let e = h.member(100_000).await;
    h.set_hedge(e, true).await.unwrap();
    h.place(b, Side::Sell, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place_on(e, Side::Buy, "50000", "1", Some(PositionSide::Long))
        .await
        .unwrap();
    h.place(b, Side::Buy, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place_on(e, Side::Sell, "50000", "1", Some(PositionSide::Short))
        .await
        .unwrap();
    h.settle().await;
    let change = |side| AdjustFuturesMarginInput {
        member_id: e,
        symbol: h.symbol.clone(),
        change: MarginChange::Add,
        amount: dec("10"),
        idempotency_key: "margin-repeat".to_owned(),
        position_side: Some(side),
    };
    h.cases
        .adjust_futures_margin(change(PositionSide::Long))
        .await
        .unwrap();
    assert_eq!(
        h.cases
            .adjust_futures_margin(change(PositionSide::Short))
            .await
            .unwrap_err()
            .code(),
        "IDEMPOTENCY_CONFLICT"
    );
}

/// Holds the row lock of `member`'s position row of `side` on the test's market (created flat the
/// first time) in a transaction of its own, as a concurrent use case mid-way would.
async fn hold_position_row(h: &H, member: Uuid, side: &str) -> oxb_kernel_db::Tx<'static> {
    let mut tx = h.db.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO futures_positions (member_id, symbol, position_side, leverage) \
         VALUES ($1, $2, $3, 20) ON CONFLICT (member_id, symbol, position_side) DO NOTHING",
    )
    .bind(member)
    .bind(&h.symbol)
    .bind(side)
    .execute(tx.executor())
    .await
    .unwrap();
    sqlx::query(
        "SELECT 1 FROM futures_positions WHERE member_id = $1 AND symbol = $2 \
         AND position_side = $3 FOR UPDATE",
    )
    .bind(member)
    .bind(&h.symbol)
    .bind(side)
    .fetch_one(tx.executor())
    .await
    .unwrap();
    tx
}

/// True when the order row `id` can be locked now (no other transaction holds it).
async fn order_row_free(h: &H, id: i64) -> bool {
    let mut tx = h.db.begin().await.unwrap();
    let free = sqlx::query("SELECT id FROM futures_orders WHERE id = $1 FOR UPDATE NOWAIT")
        .bind(id)
        .fetch_optional(tx.executor())
        .await
        .is_ok();
    tx.rollback().await.unwrap();
    free
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_projector_locks_positions_before_orders() {
    // FUT-21 (OXB-15.5): a leverage change holds the member's position row, then locks its
    // orders; the projector settling a fill of the same member must wait for the position before
    // it takes any order row, else the two deadlock. While A's position row is held, a fill
    // against A's resting bid leaves the bid's row free; once released, the fill settles.
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.set_mark(50_000);
    let bid = h
        .place(a, Side::Buy, "50000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    let held = hold_position_row(&h, a, "both").await;
    let cases = Arc::clone(&h.cases);
    let symbol = h.symbol.clone();
    let sell = tokio::spawn(async move {
        cases
            .place_futures_order(PlaceFuturesOrderInput {
                member_id: b,
                symbol,
                request: OrderRequest {
                    side: Side::Sell,
                    order_type: OrderType::Limit,
                    time_in_force: Some(TimeInForce::Gtc),
                    price: Some(dec("50000")),
                    quantity: Some(dec("1")),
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
            .unwrap()
    });
    // the engine matched it; the projector is at the record, waiting on A's position
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert!(
        order_row_free(&h, bid).await,
        "the projector holds no order row while it waits on a position"
    );
    held.rollback().await.unwrap();
    sell.await.unwrap();
    h.settle().await;
    assert_eq!(h.position(a).await.0, 1_000);
    assert_eq!(h.position(b).await.0, -1_000);
    assert_eq!(h.order(bid).await.0, "filled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_margin_type_change_waits_for_a_hedge_order_on_a_flat_side() {
    // RSK-51, FUT-21 (OXB-15.5): a hedge order locks its side's row, flat or not; the margin type
    // change locks every side row of the member and symbol, so it waits for the order's
    // transaction (and then finds its order) instead of flipping the type under it
    let Some(mut h) = harness().await else { return };
    let a = h.member(100_000).await;
    h.set_mark(50_000);
    h.set_hedge(a, true).await.unwrap();
    // a placement of a LONG order mid-way: it holds the flat long row
    let held = hold_position_row(&h, a, "long").await;
    let blocked = tokio::time::timeout(
        Duration::from_millis(1_500),
        h.set_margin_type(a, MarginType::Cross),
    )
    .await;
    assert!(
        blocked.is_err(),
        "the change waits on the long row the placement holds"
    );
    held.rollback().await.unwrap();
    // the order is placed: the change is refused while it is open
    h.place_on(a, Side::Buy, "49000", "1", Some(PositionSide::Long))
        .await
        .unwrap();
    assert_eq!(
        h.set_margin_type(a, MarginType::Cross)
            .await
            .unwrap_err()
            .code(),
        "MARGIN_TYPE_LOCKED"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_maker_met_by_a_replayed_close_keeps_the_size_the_book_took() {
    // FUT-22 (OXB-15.5): the copy of a liquidation close (stored again past the log's duplicate
    // window) settles neither side, but the engine took 1 BTC of C's resting 2 BTC bid: the bid's
    // row records that size (nothing taken from its hold), so it ends filled when the book's
    // last 1 BTC trades, and C holds only the position it was booked
    let Some(mut h) = harness().await else { return };
    let (a, b, c, d) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    h.open_pair(a, b).await;
    h.set_mark(46_000);
    h.place(c, Side::Buy, "46000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.liquidate(1, a, Side::Sell, 45_000, 1_000).await;
    assert_eq!(h.position(a).await.0, 0);
    assert_eq!(h.position(c).await.0, 1_000);

    let bid = h
        .place(c, Side::Buy, "46000", "2", TimeInForce::Gtc, false)
        .await
        .unwrap();
    let (_, hold, leverage) = h.order(bid).await;
    h.liquidate_copy(1, a, Side::Sell, 45_000, 1_000).await;
    let executed = |h: &H| {
        let db = h.db.clone();
        async move {
            fetch_string(
                &db,
                "SELECT executed_quantity::text FROM futures_orders WHERE id = $1::bigint",
                &[Arg::from(&bid.to_string())],
            )
            .await
        }
    };
    assert_eq!(
        h.order(bid).await,
        ("partially_filled".into(), hold, leverage),
        "nothing taken from the hold"
    );
    assert_eq!(dec(&executed(&h).await), dec("1"), "the size the book took");
    assert_eq!(h.position(c).await.0, 1_000, "C is not booked alone");

    // the book has 1 BTC of the bid left: D's sell of 1 fills it
    h.place(d, Side::Sell, "46000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.order(bid).await.0, "filled");
    assert_eq!(dec(&executed(&h).await), dec("2"));
    assert_eq!(h.position(c).await.0, 2_000);
    assert_eq!(h.position(d).await.0, -1_000);
    let mut net = 0;
    for m in [a, b, c, d] {
        net += h.position(m).await.0;
    }
    assert_eq!(net, 0, "every position has its counterparty");
    assert_eq!(
        h.members_total().await + h.fees().await + h.fund().await + h.pnl().await,
        h.deposited
    );
}

/// The ledger's use cases on the harness's components, for a reconciliation run (LED-53).
fn reconcile_cases(h: &H) -> oxb_mod_ledger::app::UseCases {
    let d = &h.rt.deps;
    oxb_mod_ledger::app::UseCases::new(
        h.db.clone(),
        d.clock.clone(),
        d.jobs.clone(),
        d.events.clone(),
        Arc::new(Ledger::new(d.clock.clone())),
        d.guards.clone(),
        Arc::new(oxb_app::adapters::LedgerAdmin::new(d)),
    )
    .with_lock_sources(vec![Arc::new(oxb_app::adapters::LedgerFutures)])
}

/// Runs a ledger reconciliation (LED-53) and returns its drift rows of this test's settle asset,
/// one `check account expected actual` line each.
async fn drift_of_asset(h: &H) -> Vec<String> {
    let cases = reconcile_cases(h);
    let run = Uuid::new_v4();
    exec(
        &h.db,
        "INSERT INTO ledger_reconciliation_runs (id, trigger, status, created_at) \
         VALUES ($1::uuid, 'schedule', 'queued', now())",
        &[Arg::from(&run.to_string())],
    )
    .await;
    cases
        .run_reconcile(ReconcilePayload { run_id: Some(run) })
        .await
        .unwrap();
    let status = fetch_string(
        &h.db,
        "SELECT status::text FROM ledger_reconciliation_runs WHERE id = $1::uuid",
        &[Arg::from(&run.to_string())],
    )
    .await;
    assert_ne!(status, "failed", "the run completes");
    let lines = fetch_string(
        &h.db,
        "SELECT COALESCE(string_agg(\"check\"::text || ' ' || COALESCE(account_id::text, '-') || ' ' \
         || expected::text || ' ' || actual::text, '; '), '') \
         FROM ledger_reconciliation_drifts WHERE run_id = $1::uuid AND asset_id = $2::uuid",
        &[Arg::from(&run.to_string()), Arg::from(&h.asset.to_string())],
    )
    .await;
    lines
        .split("; ")
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn position_margin_reconciles_with_zero_drift_through_its_life() {
    // LED-53, FUT-13, FUT-16, RSK-25, RSK-34: a member's futures `locked` is its open holds plus
    // its positions' margin; the reconciliation counts both, so opening, adding margin, adding to,
    // reducing, funding, liquidating and closing a position leave no drift.
    let Some(mut h) = harness().await else { return };
    let (a, b, c) = (
        h.member(100_000).await,
        h.member(100_000).await,
        h.member(100_000).await,
    );
    let none: Vec<String> = Vec::new();
    h.open_pair(a, b).await;
    assert_eq!(drift_of_asset(&h).await, none, "open");

    // a resting order: its hold sits next to the margin in `locked`
    h.place(a, Side::Buy, "49000", "0.1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.cases
        .adjust_futures_margin(AdjustFuturesMarginInput {
            member_id: a,
            symbol: h.symbol.clone(),
            change: MarginChange::Add,
            amount: dec("1000"),
            idempotency_key: Uuid::new_v4().to_string(),
            position_side: None,
        })
        .await
        .unwrap();
    assert_eq!(h.position(a).await.2, 6_000 * USDT);
    assert_eq!(
        drift_of_asset(&h).await,
        none,
        "margin added, an order held"
    );

    // add to the long, then reduce it
    h.place(c, Side::Sell, "50000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Buy, "50000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await.0, 1_500);
    assert_eq!(drift_of_asset(&h).await, none, "added to");
    h.place(c, Side::Buy, "50500", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Sell, "50500", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(h.position(a).await.0, 1_000);
    assert_eq!(drift_of_asset(&h).await, none, "reduced");

    // funding: the long pays from its margin, the short receives into it
    let pay = |member, long, usdt: i128| FundingPayment {
        member,
        long,
        amount: usdt * USDT,
        due: usdt.abs() * USDT,
    };
    assert!(
        h.cases
            .apply_funding(&FundingApplication {
                symbol: h.symbol.clone(),
                funding_time: 28_800_000,
                payments: vec![pay(a, true, -5), pay(b, false, 5)],
            })
            .await
            .unwrap()
    );
    assert_eq!(drift_of_asset(&h).await, none, "funded");

    // a partial liquidation of the short (bankruptcy above 55 000), then a full close of all
    h.set_mark(54_000);
    h.place(c, Side::Sell, "54000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.liquidate(1, b, Side::Buy, 55_000, 500).await;
    assert_eq!(h.position(b).await.0, -500);
    assert_eq!(drift_of_asset(&h).await, none, "liquidated in part");

    h.place(b, Side::Buy, "54000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(c, Side::Buy, "54000", "0.5", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.place(a, Side::Sell, "54000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    assert_eq!(
        (
            h.position(a).await.0,
            h.position(b).await.0,
            h.position(c).await.0
        ),
        (0, 0, 0)
    );
    assert_eq!(drift_of_asset(&h).await, none, "closed");
}

// ---- OXB-16: preview, fee-only closes and the original request of a retry --------------------

fn limit_request(side: Side, price: &str, qty: &str, reduce_only: bool) -> OrderRequest {
    OrderRequest {
        side,
        order_type: OrderType::Limit,
        time_in_force: Some(TimeInForce::Gtc),
        price: Some(dec(price)),
        quantity: Some(dec(qty)),
        reduce_only,
        stop_price: None,
        working_type: None,
        close_position: false,
        take_profit_price: None,
        stop_loss_price: None,
    }
}

impl H {
    async fn preview(
        &self,
        member: Uuid,
        request: OrderRequest,
        percent: Option<u8>,
        leverage: u32,
    ) -> oxb_mod_futures::app::PreviewFuturesOrder {
        self.cases
            .preview_futures_order(oxb_mod_futures::app::PreviewFuturesOrderInput {
                member_id: member,
                symbol: self.symbol.clone(),
                request,
                quantity_percent: percent,
                leverage,
                position_side: None,
            })
            .await
            .unwrap()
    }

    async fn place_request(
        &self,
        member: Uuid,
        request: OrderRequest,
        key: &str,
    ) -> Result<oxb_mod_futures::app::FuturesOrder, AppError> {
        let placed = self
            .cases
            .place_futures_order(PlaceFuturesOrderInput {
                member_id: member,
                symbol: self.symbol.clone(),
                request,
                client_order_id: None,
                idempotency_key: key.to_owned(),
            })
            .await?;
        Ok(placed.order)
    }

    /// Rows a member owns in the futures tables, to prove a read creates none.
    async fn futures_rows(&self, member: Uuid) -> i64 {
        let member = member.to_string();
        let mut total = 0;
        for table in [
            "futures_orders",
            "futures_positions",
            "futures_position_modes",
            "futures_leverage_settings",
            "futures_margin_settings",
        ] {
            let exists = fetch_i64(
                &self.db,
                "SELECT COUNT(*)::bigint FROM information_schema.tables WHERE table_name = $1",
                &[Arg::from(table)],
            )
            .await;
            if exists == 0 {
                continue;
            }
            total += fetch_i64(
                &self.db,
                &format!("SELECT COUNT(*)::bigint FROM {table} WHERE member_id = $1::uuid"),
                &[Arg::from(&member)],
            )
            .await;
        }
        total
    }

    async fn ledger_entries_total(&self) -> i64 {
        fetch_i64(
            &self.db,
            "SELECT COUNT(*)::bigint FROM ledger_postings WHERE asset_id = $1::uuid",
            &[Arg::from(&self.asset.to_string())],
        )
        .await
    }

    async fn orders_of(&self, member: Uuid) -> i64 {
        fetch_i64(
            &self.db,
            "SELECT COUNT(*)::bigint FROM futures_orders WHERE member_id = $1::uuid",
            &[Arg::from(&member.to_string())],
        )
        .await
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_preview_matches_the_gateway_hold_and_changes_nothing() {
    // FUT-27, FUT-28, RSK-7: one buy of 1 at 49 000, 10×: margin 4 900 + fee 24.5
    let Some(mut h) = harness().await else { return };
    let a = h.member(20_000).await;
    h.set_mark(50_000);
    let rows = h.futures_rows(a).await;
    let entries = h.ledger_entries_total().await;
    let free = h.available(a).await;
    let ask = limit_request(Side::Buy, "49000", "1", false);

    for _ in 0..3 {
        let q = h.preview(a, ask.clone(), None, 10).await;
        assert!(q.eligible, "{:?}", q.refusal_code);
        assert_eq!(q.admitted_quantity, dec("1"));
        assert_eq!(q.initial_margin, dec("4900"));
        assert_eq!(q.fee_reserve, dec("24.5"));
        assert_eq!(q.total_required, dec("4924.5"));
    }
    // a read: no order, hold, position, setting or ledger entry; a first-time member included
    assert_eq!(h.futures_rows(a).await, rows);
    assert_eq!(h.ledger_entries_total().await, entries);
    assert_eq!(h.available(a).await, free);
    assert_eq!(h.orders_of(a).await, 0);

    // the gateway holds exactly what the preview said
    let order = h
        .place_request(a, ask, &Uuid::new_v4().to_string())
        .await
        .unwrap();
    h.settle().await;
    assert_eq!(h.order(order.id).await, ("new".into(), 4_924_500_000, 10));
    assert_eq!(h.locked(a).await, 4_924_500_000);
    assert_eq!(h.available(a).await, free - 4_924_500_000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_percentage_is_the_largest_size_the_gateway_admits() {
    // FUT-27: 100 % of 1 000 USDT at 10×: the next lot would not be admitted
    let Some(mut h) = harness().await else { return };
    let a = h.member(1_000).await;
    h.set_mark(50_000);
    let ask = limit_request(Side::Buy, "49000", "1", false);

    let q = h.preview(a, ask.clone(), Some(100), 10).await;
    assert!(q.eligible);
    assert!(q.admitted_quantity > dec("0"));
    assert!(q.total_required <= dec("1000"));
    let step = dec("0.001");
    // the gateway admits the quoted size
    let fits = h
        .place_request(
            a,
            limit_request(Side::Buy, "49000", &q.admitted_quantity.to_string(), false),
            &Uuid::new_v4().to_string(),
        )
        .await
        .unwrap();
    assert_eq!(fits.status.as_str(), "new");
    // and refuses one lot more on a fresh member of the same funds
    let b = h.member(1_000).await;
    let more = (q.admitted_quantity + step).to_string();
    let err = h
        .place_request(
            b,
            limit_request(Side::Buy, "49000", &more, false),
            &Uuid::new_v4().to_string(),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code(), "INSUFFICIENT_MARGIN");

    // 0 % and an empty wallet have no affordable size, and say so
    let none = h.preview(a, ask.clone(), Some(0), 10).await;
    assert!(!none.eligible);
    assert_eq!(none.refusal_code.as_deref(), Some("NO_AFFORDABLE_SIZE"));
    let broke = Uuid::new_v4(); // a first-time member with no wallet
    let tiny = h.preview(broke, ask, Some(100), 10).await;
    assert!(!tiny.eligible);
    assert_eq!(tiny.admitted_quantity, dec("0"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_reducing_order_needs_only_its_fee() {
    // FUT-26, RSK-7: A holds 1 long at 50 000 with 5 000 margin and ~975 free; closing needs
    // no initial margin, only the fee reserve
    let Some(mut h) = harness().await else { return };
    let a = h.member(6_000).await;
    let b = h.member(100_000).await;
    h.open_pair(a, b).await;
    assert!(h.available(a).await < 5_000 * USDT);

    let close = limit_request(Side::Sell, "50000", "1", true);
    let q = h.preview(a, close.clone(), None, 10).await;
    assert!(q.eligible, "{:?}", q.refusal_code);
    assert_eq!(q.initial_margin, dec("0"));
    assert!(q.fee_reserve > dec("0"));
    assert_eq!(q.reducing_quantity, dec("1"));
    assert_eq!(q.opening_quantity, dec("0"));

    let order = h
        .place_request(a, close, &Uuid::new_v4().to_string())
        .await
        .unwrap();
    // the hold is the fee reserve alone
    assert_eq!(
        h.order(order.id).await.1,
        (q.fee_reserve * Decimal::from(USDT)).trunc().mantissa()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_repeat_is_compared_with_the_original_request_not_the_clipped_order() {
    // XAP-40: a reduce-only order asked for 5 is clipped to the position of 1; the same key and
    // the same request repeats the order, another original quantity conflicts
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.open_pair(a, b).await;
    let before = h.orders_of(a).await;
    let key = Uuid::new_v4().to_string();
    let asked = limit_request(Side::Sell, "52000", "5", true);

    let first = h.place_request(a, asked.clone(), &key).await.unwrap();
    assert_eq!(dec(&first.quantity), dec("1"), "clipped to the position");
    let again = h.place_request(a, asked.clone(), &key).await.unwrap();
    assert_eq!(again.id, first.id);
    assert_eq!(h.orders_of(a).await, before + 1);

    // the clipped quantity is not what was asked: sending it with the key is another request
    let clipped = limit_request(Side::Sell, "52000", "1", true);
    assert_eq!(
        h.place_request(a, clipped, &key).await.unwrap_err().code(),
        "IDEMPOTENCY_CONFLICT"
    );
    // so is any other field
    let other = limit_request(Side::Sell, "52500", "5", true);
    assert_eq!(
        h.place_request(a, other, &key).await.unwrap_err().code(),
        "IDEMPOTENCY_CONFLICT"
    );

    // the order ends (cancelled by the book filling it away or filled): the repeat still answers
    let stored = fetch_string(
        &h.db,
        "SELECT original_request->>'v' FROM futures_orders WHERE id = $1::bigint",
        &[Arg::from(&first.id.to_string())],
    )
    .await;
    assert_eq!(stored, "1");
    h.place(b, Side::Buy, "52000", "1", TimeInForce::Gtc, false)
        .await
        .unwrap();
    h.settle().await;
    let after = h.place_request(a, asked, &key).await.unwrap();
    assert_eq!(after.id, first.id);
    assert_eq!(h.orders_of(a).await, before + 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_legacy_order_without_a_snapshot_is_compared_field_by_field() {
    // XAP-40: a null `original_request` falls back to the stored fields, quantity included
    let Some(mut h) = harness().await else { return };
    let a = h.member(100_000).await;
    h.set_mark(50_000);
    let key = Uuid::new_v4().to_string();
    let ask = limit_request(Side::Buy, "49000", "1", false);
    let first = h.place_request(a, ask.clone(), &key).await.unwrap();
    exec(
        &h.db,
        "UPDATE futures_orders SET original_request = NULL WHERE id = $1::bigint",
        &[Arg::from(&first.id.to_string())],
    )
    .await;

    assert_eq!(
        h.place_request(a, ask, &key).await.unwrap().id,
        first.id,
        "the same fields repeat"
    );
    let bigger = limit_request(Side::Buy, "49000", "2", false);
    assert_eq!(
        h.place_request(a, bigger, &key).await.unwrap_err().code(),
        "IDEMPOTENCY_CONFLICT"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_requests_with_one_key_book_one_order_and_one_hold() {
    // XAP-2: two requests racing on a key have one winner, one hold
    let Some(mut h) = harness().await else { return };
    let a = h.member(20_000).await;
    h.set_mark(50_000);
    let key = Uuid::new_v4().to_string();
    let ask = limit_request(Side::Buy, "49000", "1", false);

    let (x, y) = tokio::join!(
        h.place_request(a, ask.clone(), &key),
        h.place_request(a, ask.clone(), &key)
    );
    let ids: Vec<i64> = [x, y]
        .into_iter()
        .filter_map(Result::ok)
        .map(|o| o.id)
        .collect();
    assert!(!ids.is_empty());
    assert!(ids.iter().all(|i| *i == ids[0]));
    assert_eq!(h.orders_of(a).await, 1);
    assert_eq!(h.locked(a).await, 4_924_500_000);
    assert_eq!(h.available(a).await, 20_000 * USDT - 4_924_500_000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_quote_does_not_bind_the_gateway() {
    // FUT-28: the balance changes after the quote; admission revalidates, nothing goes negative
    let Some(mut h) = harness().await else { return };
    let a = h.member(5_000).await;
    h.set_mark(50_000);
    let ask = limit_request(Side::Buy, "49000", "1", false);
    let q = h.preview(a, ask.clone(), None, 10).await;
    assert!(q.eligible);
    // another order takes the collateral
    h.place_request(
        a,
        limit_request(Side::Buy, "49000", "0.5", false),
        &Uuid::new_v4().to_string(),
    )
    .await
    .unwrap();
    let before = h.available(a).await;
    let err = h
        .place_request(a, ask, &Uuid::new_v4().to_string())
        .await
        .unwrap_err();
    assert_eq!(err.code(), "INSUFFICIENT_MARGIN");
    assert_eq!(h.available(a).await, before);
    assert!(before >= 0);
}

fn stop_market(side: Side, stop: &str, qty: &str) -> OrderRequest {
    OrderRequest {
        order_type: OrderType::StopMarket,
        time_in_force: None,
        price: None,
        stop_price: Some(dec(stop)),
        ..limit_request(side, "50000", qty, false)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_that_would_trigger_at_once_is_refused_by_the_preview_as_by_the_gateway() {
    // FUT-9, FUT-27: the preview answers what placement would
    let Some(mut h) = harness().await else { return };
    let a = h.member(20_000).await;
    h.set_mark(50_000);
    let now = stop_market(Side::Buy, "49000", "1");
    let q = h.preview(a, now.clone(), None, 10).await;
    assert!(!q.eligible);
    assert_eq!(q.refusal_code.as_deref(), Some("WOULD_IMMEDIATELY_TRIGGER"));
    assert_eq!(
        q.available_before,
        dec("20000"),
        "a refusal keeps the funds"
    );
    let err = h
        .place_request(a, now, &Uuid::new_v4().to_string())
        .await
        .unwrap_err();
    assert_eq!(err.code(), "WOULD_IMMEDIATELY_TRIGGER");
    // above the mark the stop is held, and the preview says so
    let held = stop_market(Side::Buy, "51000", "1");
    assert!(h.preview(a, held, None, 10).await.eligible);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_take_profit_on_one_side_is_refused_by_the_preview_as_by_the_gateway() {
    // FUT-8, FUT-27: one take-profit per position side
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(100_000).await, h.member(100_000).await);
    h.open_pair(a, b).await;
    h.cases
        .place_futures_order(take_profit(&h, a, Side::Sell, "52000"))
        .await
        .unwrap();
    let second = OrderRequest {
        order_type: OrderType::TakeProfit,
        time_in_force: None,
        price: None,
        stop_price: Some(dec("53000")),
        ..limit_request(Side::Sell, "50000", "1", true)
    };
    let q = h.preview(a, second.clone(), None, 10).await;
    assert!(!q.eligible);
    assert_eq!(q.refusal_code.as_deref(), Some("VALIDATION_FAILED"));
    let err = h
        .place_request(a, second, &Uuid::new_v4().to_string())
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_FAILED");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_leverage_shortfall_answers_with_the_funds() {
    // FUT-27, RSK-10: a lower leverage needs a top-up the wallet lacks; the refusal carries the
    // free collateral, not zeros
    let Some(mut h) = harness().await else { return };
    let (a, b) = (h.member(6_000).await, h.member(100_000).await);
    h.open_pair(a, b).await;
    let free = h.available(a).await;
    let q = h
        .preview(a, limit_request(Side::Buy, "49000", "0.1", false), None, 2)
        .await;
    assert!(!q.eligible);
    assert_eq!(q.refusal_code.as_deref(), Some("INSUFFICIENT_MARGIN"));
    assert!(q.available_before > dec("0"));
    assert_eq!(
        q.available_before * Decimal::from(USDT),
        Decimal::from(free)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_already_reached_is_refused_before_a_size_is_found() {
    // FUT-9, FUT-28: placement judges the stop before the margin, so a percentage with no
    // affordable lot answers the stop, not NO_AFFORDABLE_SIZE
    let Some(mut h) = harness().await else { return };
    let a = h.member(1).await;
    h.set_mark(50_000);
    let q = h
        .preview(a, stop_market(Side::Buy, "49000", "1"), Some(100), 10)
        .await;
    assert_eq!(q.refusal_code.as_deref(), Some("WOULD_IMMEDIATELY_TRIGGER"));
    assert_eq!(
        q.available_before,
        dec("1"),
        "the refusal carries the funds"
    );
    let q = h
        .preview(a, stop_market(Side::Buy, "51000", "1"), Some(100), 10)
        .await;
    assert_eq!(q.refusal_code.as_deref(), Some("NO_AFFORDABLE_SIZE"));
}
