//! CPY-24 benchmark: the latency from a lead fill to every copier order placed, for 1 000
//! copiers of one portfolio, on a real Postgres (`BENCH_DATABASE_URL`, migrated here).
//!
//! What is real: the fan-out transaction, the `copy_mirrors` queue, the copier batches as the
//! engine's dispatcher runs them (batches of `BATCH` wallets, at most half the pool or
//! `MAX_BATCHES` at once, each one prepare transaction, the orders at once, one record statement),
//! the pool, and the ledger through the futures-side adapter (`CopytradingMirror`): every copy
//! reads its wallet's funds and futures balances on the ledger, moves its margin out of
//! `copy:<walletId>` (`copy-margin:` entries) and sweeps it back once flat. The fills alternate
//! an open and a close, so every fill moves money for every copier. What is simulated
//! ([`BenchVenue`]): the lead's fills, the symbol and the futures order path; `place` waits
//! `BENCH_PLACE_MS` (default 1 ms) for the futures engine round trip and fills in full.
//!
//! Knobs: `BENCH_COPIERS` (1000), `BENCH_FILLS` (20, after 2 warm-up fills), `BENCH_PLACE_MS`
//! (1), `BENCH_POOL` (20, `DB_MAX_OPEN_CONNS` default), `BENCH_FAILING` (0: copiers whose margin
//! transfer fails with a database error that aborts the transaction, to measure the cost of the
//! batch splitting down to them; their opening copies must end `failed` after the retries, every
//! other copy `placed`). Exits non-zero when the p99 exceeds 200 ms; panics when a copy wallet
//! does not end with its funds.

#![allow(
    missing_docs,
    clippy::print_stdout,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::unwrap_used,
    clippy::expect_used
)]

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use oxb_app::Runtime;
use oxb_app::adapters::{
    CopytradingAccounts, CopytradingAudit, CopytradingDesk, CopytradingEligibility,
    CopytradingMirror, CopytradingStats,
};
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::{Db, Tx};
use oxb_mod_copytrading::app::{
    BATCH, CopyOrder, CopyPlaced, FillSource, Funding, MAX_BATCHES, MirrorEngine, MirrorVenue,
    MoneyQuery, StreamCursor, UseCases, VenueFill, VenueMarket, WalletMoney,
};
use oxb_mod_copytrading::domain::mirror::{MarketRules, Side};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side as LedgerSide,
    SubBalance, WalletType,
};
use rust_decimal::Decimal;
use uuid::Uuid;

/// CPY-24: p99 lead fill to mirrored order accepted.
const TARGET_P99: Duration = Duration::from_millis(200);
const SYMBOL: &str = "BTCUSDT";
/// One USDT in minor units (settle scale 6).
const USDT: i128 = 1_000_000;

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// The real futures-side adapter for the ledger; the lead's fills, the symbol and the order path
/// simulated.
struct BenchVenue {
    real: CopytradingMirror,
    asset: Uuid,
    place_delay: Duration,
    /// Wallets whose margin transfer fails and aborts the transaction (CPY-23 isolation).
    failing: HashSet<Uuid>,
    /// The last seq of the lead stream the bench published; odd seqs buy, even ones sell.
    head: AtomicI64,
    /// The copy positions the simulated order path built, by wallet.
    positions: Mutex<HashMap<Uuid, Decimal>>,
}

impl BenchVenue {
    fn position(&self, wallet: Uuid) -> Decimal {
        self.positions
            .lock()
            .unwrap()
            .get(&wallet)
            .copied()
            .unwrap_or_default()
    }
}

#[async_trait]
impl MirrorVenue for BenchVenue {
    async fn lead_fills(
        &self,
        _account: Uuid,
        cursors: &[StreamCursor],
        _limit: i64,
    ) -> Result<Vec<VenueFill>, AppError> {
        let last = cursors.first().map_or(0, |c| c.last_seq);
        let head = self.head.load(Ordering::SeqCst);
        Ok(((last + 1)..=head)
            .map(|seq| VenueFill {
                source: FillSource::Stream {
                    shard: 0,
                    seq,
                    event_index: 0,
                },
                maker: false,
                symbol: SYMBOL.to_owned(),
                side: if seq % 2 == 1 { Side::Buy } else { Side::Sell },
                quantity: Decimal::ONE,
                price: Decimal::from(50_000),
                at: chrono::Utc::now(),
            })
            .collect())
    }

    async fn lead_adl_fills(
        &self,
        _account: Uuid,
        _after: Option<(chrono::DateTime<chrono::Utc>, String)>,
        _limit: i64,
    ) -> Result<Vec<VenueFill>, AppError> {
        Ok(Vec::new())
    }

    async fn market(&self, _symbol: &str) -> Result<Option<VenueMarket>, AppError> {
        Ok(Some(VenueMarket {
            rules: MarketRules {
                tick_size: Decimal::new(1, 1),
                step_size: Decimal::new(1, 3),
                min_notional: Decimal::from(5),
                max_leverage: 100,
                taker_fee_bps: 5,
                settle_scale: 6,
            },
            settle_asset_id: self.asset,
            tiers: Vec::new(),
        }))
    }

    async fn leverage(&self, _account: Uuid, _symbol: &str) -> Result<Option<u32>, AppError> {
        Ok(Some(10))
    }

    async fn balance(&self, _account: Uuid, _asset: Uuid) -> Result<i128, AppError> {
        // the lead's equity: only the copier's own controls size its copy (fixed amount)
        Ok(1_000_000 * USDT)
    }

    async fn free(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError> {
        self.real.free(account, asset).await
    }

    async fn unrealized(&self, _account: Uuid) -> Result<i128, AppError> {
        Ok(0)
    }

    async fn money(
        &self,
        tx: &mut Tx<'_>,
        wallets: &[MoneyQuery<'_>],
    ) -> Result<Vec<WalletMoney>, AppError> {
        // the ledger is real, the positions are the simulated order path's
        let mut money = self.real.money(tx, wallets).await?;
        for (m, q) in money.iter_mut().zip(wallets) {
            m.position = self.position(q.wallet);
        }
        Ok(money)
    }

    async fn fund(&self, tx: &mut Tx<'_>, moves: &[Funding]) -> Result<(), AppError> {
        if moves.iter().any(|m| self.failing.contains(&m.wallet)) {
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
        // a wallet holding a simulated position is not flat
        let free: Vec<Uuid> = wallets
            .iter()
            .copied()
            .filter(|w| self.position(*w).is_zero())
            .collect();
        self.real.flat(tx, &free).await
    }

    async fn unfund(&self, tx: &mut Tx<'_>, moves: &[Funding]) -> Result<(), AppError> {
        self.real.unfund(tx, moves).await
    }

    async fn set_leverage(
        &self,
        _wallet: Uuid,
        _symbol: &str,
        _leverage: u32,
        _key: &str,
    ) -> Result<(), AppError> {
        Ok(())
    }

    async fn place(&self, order: &CopyOrder) -> Result<CopyPlaced, AppError> {
        tokio::time::sleep(self.place_delay).await;
        let signed = match order.side {
            Side::Buy => order.quantity,
            Side::Sell => -order.quantity,
        };
        *self
            .positions
            .lock()
            .unwrap()
            .entry(order.wallet)
            .or_default() += signed;
        Ok(CopyPlaced {
            order_id: 1,
            answered: true,
            status: "filled".to_owned(),
            executed: order.quantity,
        })
    }
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    let i = ((sorted.len() as f64 * p).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[i]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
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

/// The portfolio and `copiers` fixed-amount wallets (10 USDT a copy at 10×), each with 100 USDT
/// in `copy:<walletId>` from the bench's faucet account.
async fn seed(
    db: &Db,
    ledger: &Ledger,
    faucet: &str,
    portfolio: Uuid,
    asset: Uuid,
    copiers: usize,
) -> Vec<Uuid> {
    let pool = db.pool();
    sqlx::query("INSERT INTO copy_lead_portfolios (id, member_id, nickname) VALUES ($1, $2, $3)")
        .bind(portfolio)
        .bind(ids::new())
        .bind(format!("bench{}", &portfolio.simple().to_string()[..12]))
        .execute(pool)
        .await
        .expect("portfolio");
    sqlx::query("UPDATE copy_lead_portfolios SET max_copiers = $2 WHERE id = $1")
        .bind(portfolio)
        .bind(i32::try_from(copiers).unwrap_or(i32::MAX))
        .execute(pool)
        .await
        .expect("max copiers");
    let wallets: Vec<Uuid> = (0..copiers).map(|_| ids::new()).collect();
    for chunk in wallets.chunks(500) {
        let copier_ids: Vec<Uuid> = chunk.iter().map(|_| ids::new()).collect();
        sqlx::query(
            "INSERT INTO copy_wallets (id, copier_id, portfolio_id, asset_id, mode, fixed_margin, \
             leverage, invested, high_water_mark, profit_share_bps, created_at) \
             SELECT w, c, $3, $4, 'fixed_amount', $5, 10, $6, $6, 1000, now() - interval '1 minute' \
             FROM UNNEST($1::uuid[], $2::uuid[]) AS t(w, c)",
        )
        .bind(chunk)
        .bind(&copier_ids)
        .bind(portfolio)
        .bind(asset)
        .bind(i64::try_from(10 * USDT).unwrap_or(i64::MAX))
        .bind(i64::try_from(100 * USDT).unwrap_or(i64::MAX))
        .execute(pool)
        .await
        .expect("wallets");
    }
    let mut tx = db.begin().await.expect("begin");
    let from = ledger
        .account(
            &mut tx,
            &futures_key(Owner::System(faucet.to_owned()), asset),
        )
        .await
        .expect("faucet");
    for w in &wallets {
        let to = ledger
            .account(
                &mut tx,
                &futures_key(Owner::System(format!("copy:{w}")), asset),
            )
            .await
            .expect("funds account");
        let amount = Amount::from_minor(100 * USDT);
        ledger
            .post(
                &mut tx,
                &NewEntry {
                    idempotency_key: format!("{faucet}:{w}"),
                    kind: EntryKind::Transfer,
                    reference: None,
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: from,
                            side: LedgerSide::Debit,
                            amount,
                        },
                        NewPosting {
                            account_id: to,
                            side: LedgerSide::Credit,
                            amount,
                        },
                    ],
                },
            )
            .await
            .expect("fund the copy wallet");
    }
    tx.commit().await.expect("commit");
    wallets
}

#[tokio::main]
async fn main() {
    let Ok(url) = std::env::var("BENCH_DATABASE_URL") else {
        println!("skipped: set BENCH_DATABASE_URL (an empty Postgres; the bench migrates it)");
        return;
    };
    let copiers: usize = env("BENCH_COPIERS", 1000);
    let fills: usize = env("BENCH_FILLS", 20);
    let warmup = 2usize;
    let place_ms: u64 = env("BENCH_PLACE_MS", 1);
    let failing: usize = env("BENCH_FAILING", 0);
    let pool_size: u32 = env("BENCH_POOL", 20);
    let pool_text = pool_size.to_string();
    let pairs = vec![
        ("DATABASE_URL", url.as_str()),
        ("DB_MAX_OPEN_CONNS", pool_text.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ];
    let cfg = Config::from_vars(&Vars::from_pairs(pairs)).expect("config");
    let rt = Runtime::build(cfg).await.expect("runtime");
    let deps = rt.deps.clone();
    let db = deps.db.clone();
    oxb_kernel_db::migrate_up(&db).await.expect("migrate");

    let asset: Uuid = sqlx::query_scalar("SELECT id FROM assets WHERE code = 'USDT'")
        .fetch_one(db.pool())
        .await
        .expect("the USDT asset (migrations seed it)");
    let ledger = Ledger::new(deps.clock.clone());
    let faucet = format!(
        "bench_faucet:{}",
        ids::new().simple().to_string()[..12].to_uppercase()
    );
    let portfolio = ids::new();
    let wallets = seed(&db, &ledger, &faucet, portfolio, asset, copiers).await;
    let venue = Arc::new(BenchVenue {
        real: CopytradingMirror::new(&deps),
        asset,
        place_delay: Duration::from_millis(place_ms),
        failing: wallets.iter().take(failing).copied().collect(),
        head: AtomicI64::new(0),
        positions: Mutex::default(),
    });
    let cases = Arc::new(UseCases::new(
        db.clone(),
        deps.clock.clone(),
        Arc::new(CopytradingEligibility::new(&deps)),
        Arc::new(CopytradingAccounts::new(&deps)),
        Arc::new(CopytradingDesk::new(&deps)),
        Arc::new(CopytradingStats::new(&deps)),
        deps.guards.clone(),
        Arc::new(CopytradingAudit::new(&deps)),
    ));
    let engine = Arc::new(MirrorEngine::new(
        db.clone(),
        deps.clock.clone(),
        cases,
        venue.clone(),
        50,
    ));

    let permits = Arc::new(tokio::sync::Semaphore::new(
        (pool_size as usize / 2).clamp(1, MAX_BATCHES),
    ));
    let mut fan_times = Vec::new();
    let mut all = Vec::new(); // per copier order: lead fill visible -> its copy worked
    let mut totals = Vec::new(); // per fill: lead fill visible -> all copiers done
    for round in 0..(warmup + fills) {
        venue.head.fetch_add(1, Ordering::SeqCst);
        let t0 = Instant::now();
        let woken = engine.fan_out(portfolio, &[], 50).await.expect("fan_out");
        let fan = t0.elapsed();
        assert_eq!(woken.len(), copiers, "every wallet got a copy");
        // what the dispatcher does: batches of `BATCH` wallets, a bounded number at once; a
        // copier's order is accepted when its outcome is recorded
        let done = Arc::new(Mutex::new(Vec::with_capacity(copiers)));
        let mut set = tokio::task::JoinSet::new();
        for chunk in woken.chunks(BATCH) {
            let engine = Arc::clone(&engine);
            let permits = Arc::clone(&permits);
            let done = Arc::clone(&done);
            let chunk = chunk.to_vec();
            set.spawn(async move {
                let _permit = permits.acquire_owned().await.expect("permit");
                let record = move |ids: &[Uuid]| {
                    let at = t0.elapsed();
                    done.lock().expect("done").extend(ids.iter().map(|_| at));
                };
                engine.work_chunk(&chunk, &record).await;
            });
        }
        while let Some(d) = set.join_next().await {
            d.expect("task");
        }
        let done = std::mem::take(&mut *done.lock().expect("done"));
        assert!(done.len() >= copiers, "every copier worked");
        let total = t0.elapsed();
        if round >= warmup {
            fan_times.push(fan);
            totals.push(total);
            all.extend(done);
        }
    }
    let failing_ids: Vec<Uuid> = wallets.iter().take(failing).copied().collect();
    // a failing copier never opens, so its closing copies have nothing to reduce and are placed
    let (wrong_ok, wrong_failing): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE NOT wallet_id = ANY($2) AND status <> 'placed'), \
         count(*) FILTER (WHERE wallet_id = ANY($2) AND lead_side = 'buy' AND status <> 'failed') \
         FROM copy_mirrors WHERE portfolio_id = $1",
    )
    .bind(portfolio)
    .bind(&failing_ids)
    .fetch_one(db.pool())
    .await
    .expect("count");
    assert_eq!(wrong_ok, 0, "every copy of a working copier ended `placed`");
    assert_eq!(
        wrong_failing, 0,
        "every opening copy of a failing copier ended `failed`"
    );
    // the money moved and came back: no copy wallet lost or gained any (no fee or PnL is
    // simulated), and after the last fill (a close) each holds it all in `copy:<walletId>`
    let keys: Vec<AccountKey> = wallets
        .iter()
        .flat_map(|w| {
            [
                futures_key(Owner::System(format!("copy:{w}")), asset),
                futures_key(Owner::Member(*w), asset),
            ]
        })
        .collect();
    let held: i128 = ledger
        .balances_of(db.conn(), &keys)
        .await
        .expect("balances")
        .into_iter()
        .sum();
    assert_eq!(
        held,
        100 * USDT * copiers as i128,
        "every copy wallet holds its 100 USDT"
    );

    all.sort();
    totals.sort();
    fan_times.sort();
    let p50 = percentile(&all, 0.50);
    let p99 = percentile(&all, 0.99);
    println!(
        "CPY-24 mirroring latency, real ledger: {copiers} copiers ({failing} failing), {fills} fills, pool {pool_size}, place {place_ms} ms"
    );
    println!(
        "  fan-out commit        p50 {:7.1} ms  p99 {:7.1} ms",
        ms(percentile(&fan_times, 0.5)),
        ms(percentile(&fan_times, 0.99))
    );
    println!(
        "  fill -> copier order  p50 {:7.1} ms  p99 {:7.1} ms  max {:7.1} ms  (per copier, {} samples)",
        ms(p50),
        ms(p99),
        ms(*all.last().expect("samples")),
        all.len()
    );
    println!(
        "  fill -> all {copiers} done  p50 {:7.1} ms  p99 {:7.1} ms",
        ms(percentile(&totals, 0.5)),
        ms(percentile(&totals, 0.99))
    );
    println!(
        "  (the 50 ms fan-out poll interval comes on top: up to 50 ms before the fill is read)"
    );
    if p99 > TARGET_P99 {
        println!(
            "FAIL: p99 {:.1} ms > {} ms (CPY-24)",
            ms(p99),
            TARGET_P99.as_millis()
        );
        std::process::exit(1);
    }
    println!("PASS: p99 <= {} ms (CPY-24)", TARGET_P99.as_millis());
}
