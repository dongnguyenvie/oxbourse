//! Shared harness of the copytrading suites (OXB-9.11): the real modules over HTTP (tower
//! `oneshot`, the `admin_common` app) and, beside them, the copytrading use cases and the mirroring
//! engine on the real ledger adapters with a settable clock. The futures side of the engine is the
//! real `CopytradingMirror` (lead fills read from `futures_trades`, the copy wallet's funds moved on
//! the ledger, the symbol from `futures_markets`) except the order path: [`TestVenue`] fills an
//! order at once from memory (no matching shard), so a copy's positions live in the venue.
//! Each test runs on a fresh migrated database of its own next to `TEST_DATABASE_URL`'s (skipped when
//! unset), dropped with its harness.
//! Each test makes its own members, portfolios, market symbol and perp shard, so the suites run in
//! parallel on one database; the money checks are scoped to the test's own accounts.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_app::adapters::{
    CopytradingAccounts, CopytradingAudit, CopytradingDesk, CopytradingEligibility,
    CopytradingMirror, CopytradingStats,
};
use oxb_infra_security::{AUDIENCE_MEMBER, Claims};
use oxb_kernel_core::{AppError, FixedClock};
use oxb_kernel_db::Tx;
use oxb_kernel_testkit::{email, seed_session, seed_user};
use oxb_mod_copytrading::app::{
    CopyOrder, CopyPlaced, Funding, MirrorEngine, MirrorVenue, MoneyQuery, StreamCursor, UseCases,
    VenueFill, VenueMarket, WalletMoney,
};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, WalletType,
};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::admin_common::{App, Resp};

/// 1 USDT in minor units (scale 6).
pub const USDT: i64 = 1_000_000;

/// What the test venue does with the orders of one wallet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behaviour {
    /// Fills the whole order.
    Fill,
    /// Fills this fraction (in tenths) and cancels the rest (an IOC beyond the cap, CPY-21).
    Partial(u32),
    /// Answers a server error (the order path is down).
    ServerError,
    /// Answers `rejected`.
    Reject,
    /// Accepts and fills the order, then answers a server error: the order exists, the engine
    /// does not know it (its answer was lost).
    AcceptThenFail,
    /// Accepts and fills the order, then never answers: the batch is cancelled (the process
    /// stops) before the outcome is recorded.
    AcceptThenHang,
}

/// The futures side of the engine: the real adapter, with the order path in memory.
pub struct TestVenue {
    real: CopytradingMirror,
    /// Positions of copy wallets by (wallet, symbol), signed.
    pub positions: Mutex<HashMap<(Uuid, String), Decimal>>,
    /// Every order the engine placed, in order; a key repeated on one account is placed once, as
    /// the futures idempotency keys are per account (CPY-22, XAP-2).
    pub orders: Mutex<Vec<CopyOrder>>,
    /// The order and answer of each key: the same key with another payload is
    /// `IDEMPOTENCY_CONFLICT`, as `placeFuturesOrder` answers (XAP-2).
    by_key: Mutex<HashMap<(Uuid, String), (CopyOrder, CopyPlaced)>>,
    /// Leverage changes asked of the venue (wallet, symbol, leverage).
    pub leverages: Mutex<Vec<(Uuid, String, u32)>>,
    /// Wallets whose leverage change the venue refuses (422, as `setFuturesLeverage` answers a
    /// leverage above the bracket, RSK-10).
    pub refuse_leverage: Mutex<HashSet<Uuid>>,
    pub behaviour: Mutex<HashMap<Uuid, Behaviour>>,
    /// Wallets whose margin transfer fails with a database error that aborts the transaction.
    pub abort_fund: Mutex<HashSet<Uuid>>,
    /// The lead's leverage per account (else the real one, else 1).
    pub lead_leverage: Mutex<HashMap<Uuid, u32>>,
    /// Unrealized PnL per account, minor units (0 when absent).
    pub unrealized: Mutex<HashMap<Uuid, i128>>,
    /// Waits before answering an order (a slow futures engine).
    pub place_delay: Mutex<Duration>,
    /// Order placements in flight now: counted while `place` runs, and not any more once its
    /// future is dropped (a cancelled batch).
    pub placing: std::sync::atomic::AtomicUsize,
    next_order: AtomicI64,
}

impl TestVenue {
    pub fn position(&self, wallet: Uuid, symbol: &str) -> Decimal {
        self.positions
            .lock()
            .unwrap()
            .get(&(wallet, symbol.to_owned()))
            .copied()
            .unwrap_or_default()
    }

    pub fn orders_of(&self, wallet: Uuid) -> Vec<CopyOrder> {
        self.orders
            .lock()
            .unwrap()
            .iter()
            .filter(|o| o.wallet == wallet)
            .cloned()
            .collect()
    }

    pub fn behave(&self, wallet: Uuid, b: Behaviour) {
        self.behaviour.lock().unwrap().insert(wallet, b);
    }

    fn holds(&self, wallet: Uuid) -> bool {
        self.positions
            .lock()
            .unwrap()
            .iter()
            .any(|((w, _), q)| *w == wallet && !q.is_zero())
    }
}

#[async_trait]
impl MirrorVenue for TestVenue {
    async fn lead_fills(
        &self,
        account: Uuid,
        cursors: &[StreamCursor],
        limit: i64,
    ) -> Result<Vec<VenueFill>, AppError> {
        self.real.lead_fills(account, cursors, limit).await
    }

    async fn lead_adl_fills(
        &self,
        account: Uuid,
        after: Option<(chrono::DateTime<chrono::Utc>, String)>,
        limit: i64,
    ) -> Result<Vec<VenueFill>, AppError> {
        self.real.lead_adl_fills(account, after, limit).await
    }

    async fn market(&self, symbol: &str) -> Result<Option<VenueMarket>, AppError> {
        self.real.market(symbol).await
    }

    async fn leverage(&self, account: Uuid, symbol: &str) -> Result<Option<u32>, AppError> {
        if let Some(l) = self.lead_leverage.lock().unwrap().get(&account) {
            return Ok(Some(*l));
        }
        self.real.leverage(account, symbol).await
    }

    async fn balance(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError> {
        self.real.balance(account, asset).await
    }

    async fn free(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError> {
        self.real.free(account, asset).await
    }

    async fn unrealized(&self, account: Uuid) -> Result<i128, AppError> {
        Ok(self
            .unrealized
            .lock()
            .unwrap()
            .get(&account)
            .copied()
            .unwrap_or(0))
    }

    async fn money(
        &self,
        tx: &mut Tx<'_>,
        wallets: &[MoneyQuery<'_>],
    ) -> Result<Vec<WalletMoney>, AppError> {
        // the ledger is real, the positions are this venue's
        let mut money = self.real.money(tx, wallets).await?;
        for (m, q) in money.iter_mut().zip(wallets) {
            m.position = q
                .symbol
                .map_or(Decimal::ZERO, |s| self.position(q.wallet, s));
        }
        Ok(money)
    }

    async fn fund(&self, tx: &mut Tx<'_>, moves: &[Funding]) -> Result<(), AppError> {
        let aborts = {
            let abort = self.abort_fund.lock().unwrap();
            moves.iter().any(|m| abort.contains(&m.wallet))
        };
        if aborts {
            // a database error aborts the transaction, as a broken ledger account would
            let e = sqlx::query("SELECT 1 / 0")
                .execute(tx.executor())
                .await
                .expect_err("division by zero");
            return Err(AppError::internal(e));
        }
        self.real.fund(tx, moves).await
    }

    async fn flat(&self, tx: &mut Tx<'_>, wallets: &[Uuid]) -> Result<Vec<Uuid>, AppError> {
        // the positions are this venue's: a wallet holding one is not flat
        let free: Vec<Uuid> = wallets
            .iter()
            .copied()
            .filter(|w| !self.holds(*w))
            .collect();
        self.real.flat(tx, &free).await
    }

    async fn unfund(&self, tx: &mut Tx<'_>, moves: &[Funding]) -> Result<(), AppError> {
        self.real.unfund(tx, moves).await
    }

    async fn set_leverage(
        &self,
        wallet: Uuid,
        symbol: &str,
        leverage: u32,
        _key: &str,
    ) -> Result<(), AppError> {
        if self.refuse_leverage.lock().unwrap().contains(&wallet) {
            return Err(AppError::bad_request(
                "LEVERAGE_TOO_HIGH",
                "the leverage is above the bracket",
            ));
        }
        self.leverages
            .lock()
            .unwrap()
            .push((wallet, symbol.to_owned(), leverage));
        Ok(())
    }

    async fn place(&self, order: &CopyOrder) -> Result<CopyPlaced, AppError> {
        struct InFlight<'a>(&'a std::sync::atomic::AtomicUsize);
        impl Drop for InFlight<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::SeqCst);
            }
        }
        self.placing.fetch_add(1, Ordering::SeqCst);
        let _in_flight = InFlight(&self.placing);
        let delay = *self.place_delay.lock().unwrap();
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let behaviour = self
            .behaviour
            .lock()
            .unwrap()
            .get(&order.wallet)
            .copied()
            .unwrap_or(Behaviour::Fill);
        if behaviour == Behaviour::ServerError {
            return Err(AppError::internal("the futures engine is down"));
        }
        if let Some((first, p)) = self
            .by_key
            .lock()
            .unwrap()
            .get(&(order.wallet, order.key.clone()))
        {
            if first != order {
                return Err(AppError::conflict(
                    "IDEMPOTENCY_CONFLICT",
                    "the key was used with another payload",
                ));
            }
            return Ok(p.clone());
        }
        self.orders.lock().unwrap().push(order.clone());
        let id = self.next_order.fetch_add(1, Ordering::SeqCst) + 1;
        let (status, executed) = match behaviour {
            Behaviour::Reject => ("rejected", Decimal::ZERO),
            Behaviour::Partial(tenths) => (
                "canceled",
                (order.quantity * Decimal::from(tenths) / Decimal::TEN).round_dp(3),
            ),
            _ => ("filled", order.quantity),
        };
        if !executed.is_zero() {
            let mut positions = self.positions.lock().unwrap();
            let p = positions
                .entry((order.wallet, order.symbol.clone()))
                .or_default();
            let signed = match order.side {
                oxb_mod_copytrading::domain::mirror::Side::Buy => executed,
                oxb_mod_copytrading::domain::mirror::Side::Sell => -executed,
            };
            *p += signed;
        }
        let placed = CopyPlaced {
            order_id: id,
            answered: true,
            status: status.to_owned(),
            executed,
        };
        self.by_key.lock().unwrap().insert(
            (order.wallet, order.key.clone()),
            (order.clone(), placed.clone()),
        );
        match behaviour {
            Behaviour::AcceptThenFail => Err(AppError::internal("the answer was lost")),
            Behaviour::AcceptThenHang => std::future::pending().await,
            _ => Ok(placed),
        }
    }
}

/// The daily settlement, the stats job and the engine's housekeeping act on every wallet of the
/// database, so the tests of one binary run one at a time.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Drops a test's own database when its harness goes away (a fresh database per test, so a
/// reused `TEST_DATABASE_URL` never hands the settlement job another run's in-flight wallet).
/// `Drop` is sync: the `DROP DATABASE … WITH (FORCE)` runs on a thread with its own runtime.
pub struct OwnDb {
    name: String,
}

impl Drop for OwnDb {
    fn drop(&mut self) {
        let name = std::mem::take(&mut self.name);
        let Ok(admin) = std::env::var("TEST_DATABASE_URL") else {
            return;
        };
        let _ = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async {
                if let Ok(pool) = sqlx::PgPool::connect(&admin).await {
                    let _ = sqlx::query(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))
                        .execute(&pool)
                        .await;
                    pool.close().await;
                }
            });
        })
        .join();
    }
}

/// The harness of one test.
pub struct H {
    _serial: tokio::sync::MutexGuard<'static, ()>,
    pub app: App,
    pub clock: Arc<FixedClock>,
    pub cases: Arc<UseCases>,
    pub venue: Arc<TestVenue>,
    pub engine: Arc<MirrorEngine>,
    pub usdt: Uuid,
    /// A perp market of this test, settled in USDT.
    pub symbol: String,
    /// The perp shard of this test's lead fills.
    pub shard: i32,
    seq: AtomicI64,
    /// The faucet of this test: deposits and simulated PnL come from it.
    pub faucet: String,
    /// Every member and futures account (portfolio, wallet) the test made.
    pub owners: Mutex<Vec<Uuid>>,
    pub wallets: Mutex<Vec<Uuid>>,
    /// Dropped last, after the app and its pool.
    _own_db: OwnDb,
}

macro_rules! harness {
    () => {
        match copytrading_common::start().await {
            Some(h) => h,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
                return;
            }
        }
    };
}

fn hex(n: usize) -> String {
    Uuid::new_v4().simple().to_string()[..n].to_uppercase()
}

pub async fn start() -> Option<H> {
    std::env::var("TEST_DATABASE_URL").ok()?;
    let serial = SERIAL.lock().await;
    let own = oxb_kernel_testkit::isolated_db().await?;
    let url = own.url().to_owned();
    let name = url
        .split('?')
        .next()
        .and_then(|base| base.rsplit('/').next())
        .unwrap()
        .to_owned();
    own.pool().close().await;
    let own_db = OwnDb { name };
    let app = crate::admin_common::app_with(&[
        ("DATABASE_URL", url.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ])
    .await?;
    let clock = Arc::new(FixedClock::new(Utc::now()));
    let symbol = format!("C{}USDT", hex(7));
    let shard = 3_000_000 + i32::try_from(Uuid::new_v4().as_u128() % 1_000_000_000).unwrap();
    let mut deps = app.rt.deps.clone();
    deps.clock = clock.clone();
    // the test's market is on the test's engine shard (EXC-23): the closes the copy wallets'
    // futures accounts send through `placeFuturesOrder` (CPY-13, CPY-14) are stored
    let mut config = (*deps.config).clone();
    config
        .engine
        .shards
        .insert(symbol.clone(), u32::try_from(shard).unwrap());
    deps.config = Arc::new(config);
    let venue = Arc::new(TestVenue {
        real: CopytradingMirror::new(&deps),
        positions: Mutex::default(),
        orders: Mutex::default(),
        by_key: Mutex::default(),
        leverages: Mutex::default(),
        refuse_leverage: Mutex::default(),
        behaviour: Mutex::default(),
        abort_fund: Mutex::default(),
        lead_leverage: Mutex::default(),
        unrealized: Mutex::default(),
        place_delay: Mutex::new(Duration::ZERO),
        placing: std::sync::atomic::AtomicUsize::new(0),
        next_order: AtomicI64::new(0),
    });
    let cases = Arc::new(UseCases::new(
        deps.db.clone(),
        clock.clone(),
        Arc::new(CopytradingEligibility::new(&deps)),
        Arc::new(CopytradingAccounts::new(&deps)),
        Arc::new(CopytradingDesk::new(&deps)),
        Arc::new(CopytradingStats::new(&deps)),
        deps.guards.clone(),
        Arc::new(CopytradingAudit::new(&deps)),
    ));
    let engine = Arc::new(MirrorEngine::new(
        deps.db.clone(),
        clock.clone(),
        cases.clone(),
        venue.clone(),
        deps.config.engine.copy_max_slippage_bps,
    ));
    let usdt: Uuid = sqlx::query_scalar("SELECT id FROM assets WHERE code = 'USDT'")
        .fetch_one(app.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO futures_markets (symbol, base_code, settle_asset_id, settle_code, settle_scale, \
         tick_size, step_size, min_notional, taker_fee_bps) \
         VALUES ($1, 'BTC', $2, 'USDT', 6, 0.1, 0.001, 5, 5)",
    )
    .bind(&symbol)
    .bind(usdt)
    .execute(app.pool())
    .await
    .unwrap();
    // the leverage cap lives in the market's brackets (RSK-6): one uncapped bracket at 100x
    sqlx::query(
        "INSERT INTO futures_market_brackets (symbol, bracket, notional_cap, max_leverage, mmr_bps) \
         VALUES ($1, 1, NULL, 100, 50)",
    )
    .bind(&symbol)
    .execute(app.pool())
    .await
    .unwrap();
    Some(H {
        _serial: serial,
        app,
        clock,
        cases,
        venue,
        engine,
        usdt,
        symbol,
        shard,
        seq: AtomicI64::new(0),
        faucet: format!("test_faucet:{}", hex(12)),
        owners: Mutex::default(),
        wallets: Mutex::default(),
        _own_db: own_db,
    })
}

/// A member of the test: id and member token.
pub struct Member {
    pub id: Uuid,
    pub token: String,
}

/// A lead trader with an approved portfolio.
pub struct Lead {
    pub member: Member,
    pub portfolio: Uuid,
    pub nickname: String,
}

fn futures_key(owner: Owner, asset: Uuid) -> AccountKey {
    AccountKey {
        owner,
        asset_id: asset,
        book: Book::Real,
        wallet_type: WalletType::Futures,
        sub_balance: SubBalance::Available,
    }
}

impl H {
    pub fn pool(&self) -> &sqlx::PgPool {
        self.app.pool()
    }

    pub async fn call(&self, method: &str, path: &str, token: &str, body: Option<Value>) -> Resp {
        self.app.call(method, path, Some(token), body).await
    }

    /// A member with `usdt` in the `available` of its futures wallet.
    pub async fn member(&self, usdt: i64) -> Member {
        let db = &self.app.rt.deps.db;
        let id = seed_user(db, &email("copy")).await;
        oxb_kernel_testkit::seed_consent(db, &id).await;
        let sid = seed_session(
            db,
            &id,
            &oxb_kernel_core::ids::new_string(),
            &oxb_kernel_core::ids::new_string(),
            Utc::now(),
        )
        .await;
        let token = self
            .app
            .rt
            .deps
            .tokens
            .issue(
                Claims::new(&id, &sid, AUDIENCE_MEMBER),
                chrono::Duration::hours(1),
            )
            .unwrap()
            .value;
        let id = Uuid::parse_str(&id).unwrap();
        self.owners.lock().unwrap().push(id);
        if usdt > 0 {
            self.deposit(Owner::Member(id), usdt * USDT).await;
        }
        Member { id, token }
    }

    /// One balanced `transfer` from `from` to `to` on the futures `available` accounts.
    pub async fn move_funds(&self, from: Owner, to: Owner, amount: i64, key: &str) {
        let ledger = Ledger::new(self.clock.clone());
        let mut tx = self.app.rt.deps.db.begin().await.unwrap();
        let from = ledger
            .account(&mut tx, &futures_key(from, self.usdt))
            .await
            .unwrap();
        let to = ledger
            .account(&mut tx, &futures_key(to, self.usdt))
            .await
            .unwrap();
        let amount = Amount::from_minor(i128::from(amount));
        ledger
            .post(
                &mut tx,
                &NewEntry {
                    idempotency_key: key.to_owned(),
                    kind: EntryKind::Transfer,
                    reference: None,
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: from,
                            side: Side::Debit,
                            amount,
                        },
                        NewPosting {
                            account_id: to,
                            side: Side::Credit,
                            amount,
                        },
                    ],
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    /// Credits `amount` minor units to `owner`'s futures `available` from the faucet.
    pub async fn deposit(&self, owner: Owner, amount: i64) {
        let key = format!("{}:{}", self.faucet, Uuid::new_v4());
        self.move_funds(Owner::System(self.faucet.clone()), owner, amount, &key)
            .await;
    }

    /// Realized PnL of a copy wallet (fees, funding and closed positions land in its funds
    /// account, CPY-33): a gain from the faucet, a loss to it.
    pub async fn pnl(&self, wallet: Uuid, amount: i64) {
        let funds = Owner::System(format!("copy:{wallet}"));
        let faucet = Owner::System(self.faucet.clone());
        let key = format!("{}:pnl:{}", self.faucet, Uuid::new_v4());
        if amount >= 0 {
            self.move_funds(faucet, funds, amount, &key).await;
        } else {
            self.move_funds(funds, faucet, -amount, &key).await;
        }
    }

    /// A lead trader whose portfolio exists (as approval makes it, CPY-52), with `equity` USDT in
    /// the portfolio's futures account (CPY-26).
    pub async fn lead(&self, equity: i64) -> Lead {
        let member = self.member(0).await;
        let portfolio = Uuid::now_v7();
        let nickname = format!("lead{}", hex(10).to_lowercase());
        sqlx::query(
            "INSERT INTO copy_lead_portfolios (id, member_id, nickname) VALUES ($1, $2, $3)",
        )
        .bind(portfolio)
        .bind(member.id)
        .bind(&nickname)
        .execute(self.pool())
        .await
        .unwrap();
        self.owners.lock().unwrap().push(portfolio);
        if equity > 0 {
            self.deposit(Owner::Member(portfolio), equity * USDT).await;
        }
        Lead {
            member,
            portfolio,
            nickname,
        }
    }

    /// `followLeadTrader` over HTTP; the wallet body.
    pub async fn follow(&self, copier: &Member, portfolio: Uuid, body: Value) -> Value {
        let mut b = json!({"portfolioId": portfolio});
        for (k, v) in body.as_object().unwrap() {
            b[k] = v.clone();
        }
        let r = self
            .call("POST", "/v1/copy/follows", &copier.token, Some(b))
            .await;
        assert_eq!(r.status, 201, "{:?}", r.body);
        let id = Uuid::parse_str(r.body["wallet"]["id"].as_str().unwrap()).unwrap();
        self.wallets.lock().unwrap().push(id);
        self.owners.lock().unwrap().push(id);
        r.body["wallet"].clone()
    }

    /// A fixed-ratio follow of `usdt`; the wallet id.
    pub async fn follow_ratio(&self, copier: &Member, portfolio: Uuid, usdt: i64) -> Uuid {
        let w = self
            .follow(
                copier,
                portfolio,
                json!({"amount": (usdt * USDT).to_string(), "mode": "fixed_ratio"}),
            )
            .await;
        Uuid::parse_str(w["id"].as_str().unwrap()).unwrap()
    }

    /// A lead fill of the portfolio's account on this test's symbol and shard: the lead is the
    /// taker on `side`, a stranger the maker (FUT-13).
    pub async fn lead_fill(&self, portfolio: Uuid, side: &str, qty: &str, price: &str) -> i64 {
        self.lead_fill_on(portfolio, &self.symbol.clone(), side, qty, price)
            .await
    }

    pub async fn lead_fill_on(
        &self,
        portfolio: Uuid,
        symbol: &str,
        side: &str,
        qty: &str,
        price: &str,
    ) -> i64 {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        self.trade(
            portfolio,
            Uuid::new_v4(),
            symbol,
            side,
            qty,
            price,
            0,
            0,
            Utc::now(),
            seq,
        )
        .await;
        seq
    }

    /// A `futures_trades` row with `taker` on `side`, its realized PnL and fee (minor units).
    #[allow(clippy::too_many_arguments)]
    pub async fn trade(
        &self,
        taker: Uuid,
        maker: Uuid,
        symbol: &str,
        side: &str,
        qty: &str,
        price: &str,
        taker_pnl: i64,
        taker_fee: i64,
        at: DateTime<Utc>,
        seq: i64,
    ) {
        sqlx::query(
            "INSERT INTO futures_trades (shard, seq, event_index, symbol, maker_order_id, \
             taker_order_id, maker_member_id, taker_member_id, taker_side, price, quantity, \
             quote_quantity, maker_fee, taker_fee, maker_realized_pnl, taker_realized_pnl, created_at) \
             VALUES ($1, $2, 0, $3, 1, 2, $4, $5, $6, $7::numeric, $8::numeric, \
             $7::numeric * $8::numeric, 0, $9, 0, $10, $11)",
        )
        .bind(self.shard)
        .bind(seq)
        .bind(symbol)
        .bind(maker)
        .bind(taker)
        .bind(side)
        .bind(price)
        .bind(qty)
        .bind(taker_fee)
        .bind(taker_pnl)
        .bind(at)
        .execute(self.pool())
        .await
        .unwrap();
    }

    /// The next free seq of this test's shard (for [`H::trade`]).
    pub fn next_seq(&self) -> i64 {
        self.seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Fans out the portfolio's new fills with its settings, as the engine's loop does.
    pub async fn fan_out(&self, portfolio: Uuid) -> Vec<Uuid> {
        let (allowed, slippage): (Vec<String>, Option<i32>) = sqlx::query_as(
            "SELECT allowed_symbols, max_slippage_bps FROM copy_lead_portfolios WHERE id = $1",
        )
        .bind(portfolio)
        .fetch_one(self.pool())
        .await
        .unwrap();
        let slippage = slippage.map_or(50, |s| u32::try_from(s).unwrap());
        self.engine
            .fan_out(portfolio, &allowed, slippage)
            .await
            .unwrap()
    }

    /// Works the wallets' pending copies as the dispatcher does: batches of `BATCH`.
    pub async fn work(&self, wallets: &[Uuid]) {
        for chunk in wallets.chunks(oxb_mod_copytrading::app::BATCH) {
            self.engine.work_chunk(chunk, &|_| {}).await;
        }
    }

    /// Fan-out then work.
    pub async fn mirror(&self, portfolio: Uuid) -> Vec<Uuid> {
        let woken = self.fan_out(portfolio).await;
        self.work(&woken).await;
        woken
    }

    /// The copies of a wallet, oldest first: (status, reduce, open, error, attempts).
    pub async fn copies(&self, wallet: Uuid) -> Vec<CopyRow> {
        sqlx::query_as(
            "SELECT lead_fill_key, status, reduce_quantity::text, open_quantity::text, error, \
             attempts, slippage_bps FROM copy_mirrors WHERE wallet_id = $1 ORDER BY id",
        )
        .bind(wallet)
        .fetch_all(self.pool())
        .await
        .unwrap()
    }

    /// The balance of `owner`'s futures `available`, minor units.
    pub async fn available(&self, owner: &Owner) -> i64 {
        let (user, system) = match owner {
            Owner::Member(m) => (Some(*m), None),
            Owner::System(s) => (None, Some(s.clone())),
        };
        let b: Option<String> = sqlx::query_scalar(
            "SELECT b.balance::text FROM ledger_accounts a JOIN ledger_balances b ON b.account_id = a.id \
             WHERE a.asset_id = $1 AND a.book = 'real' AND a.wallet_type = 'futures' \
             AND a.sub_balance = 'available' AND a.owner_user_id IS NOT DISTINCT FROM $2 \
             AND a.system_name IS NOT DISTINCT FROM $3",
        )
        .bind(self.usdt)
        .bind(user)
        .bind(system)
        .fetch_optional(self.pool())
        .await
        .unwrap();
        b.map_or(0, |s| s.parse::<i64>().unwrap())
    }

    pub async fn funds(&self, wallet: Uuid) -> i64 {
        self.available(&Owner::System(format!("copy:{wallet}")))
            .await
    }

    pub async fn wallet_status(&self, wallet: Uuid) -> (String, i64, i64) {
        sqlx::query_as("SELECT status, invested, high_water_mark FROM copy_wallets WHERE id = $1")
            .bind(wallet)
            .fetch_one(self.pool())
            .await
            .unwrap()
    }

    /// The money checks of every ledger move of this test (LED-3, LED-5, LED-6, WAL-0):
    /// - every entry touching the test's accounts has ≥ 2 postings and balances;
    /// - each of these accounts' cached balance equals its postings;
    /// - no member, futures account or copy wallet funds account is below zero;
    /// - the test's accounts and its faucet are a closed system: Σ credits − Σ debits = 0, so no
    ///   flow made or lost money.
    pub async fn assert_ledger_balanced(&self) {
        let owners = self.owners.lock().unwrap().clone();
        let mut systems: Vec<String> = self
            .wallets
            .lock()
            .unwrap()
            .iter()
            .map(|w| format!("copy:{w}"))
            .collect();
        systems.push(self.faucet.clone());
        let accounts: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM ledger_accounts WHERE owner_user_id = ANY($1) OR system_name = ANY($2)",
        )
        .bind(&owners)
        .bind(&systems)
        .fetch_all(self.pool())
        .await
        .unwrap();
        assert!(!accounts.is_empty(), "the test moved money");
        let bad: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM (SELECT p.entry_id FROM ledger_postings p \
             WHERE p.entry_id IN (SELECT entry_id FROM ledger_postings WHERE account_id = ANY($1)) \
             GROUP BY p.entry_id, p.asset_id \
             HAVING count(*) < 2 OR sum(CASE WHEN p.side = 'debit' THEN p.amount ELSE -p.amount END) <> 0) x",
        )
        .bind(&accounts)
        .fetch_one(self.pool())
        .await
        .unwrap();
        assert_eq!(bad, 0, "unbalanced entries (LED-3)");
        let drift: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ledger_accounts a JOIN ledger_balances b ON b.account_id = a.id \
             WHERE a.id = ANY($1) AND b.balance <> COALESCE((SELECT sum(CASE WHEN p.side = a.normal_side \
             THEN p.amount ELSE -p.amount END) FROM ledger_postings p WHERE p.account_id = a.id), 0)",
        )
        .bind(&accounts)
        .fetch_one(self.pool())
        .await
        .unwrap();
        assert_eq!(drift, 0, "cached balances equal their postings (LED-5)");
        let negative: Vec<String> = sqlx::query_scalar(
            "SELECT coalesce(a.owner_user_id::text, a.system_name) FROM ledger_accounts a \
             JOIN ledger_balances b ON b.account_id = a.id \
             WHERE a.id = ANY($1) AND b.balance < 0 AND a.system_name IS DISTINCT FROM $2",
        )
        .bind(&accounts)
        .bind(&self.faucet)
        .fetch_all(self.pool())
        .await
        .unwrap();
        assert!(negative.is_empty(), "accounts below zero: {negative:?}");
        let open: Option<String> = sqlx::query_scalar(
            "SELECT sum(CASE WHEN p.side = 'credit' THEN p.amount ELSE -p.amount END)::text \
             FROM ledger_postings p WHERE p.account_id = ANY($1)",
        )
        .bind(&accounts)
        .fetch_one(self.pool())
        .await
        .unwrap();
        assert_eq!(
            open.as_deref().unwrap_or("0"),
            "0",
            "the test's accounts are a closed system: nothing made or lost"
        );
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CopyRow {
    pub lead_fill_key: String,
    pub status: String,
    pub reduce_quantity: Option<String>,
    pub open_quantity: Option<String>,
    pub error: Option<String>,
    pub attempts: i32,
    pub slippage_bps: i32,
}

pub fn dec(s: &str) -> Decimal {
    s.parse().unwrap()
}

pub fn uuid_of(v: &Value) -> Uuid {
    Uuid::parse_str(v.as_str().unwrap()).unwrap()
}
