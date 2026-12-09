//! CPY-24 benchmark: the latency from a lead fill to every copier order placed, for 1 000
//! copiers of one portfolio, on a real Postgres (`BENCH_DATABASE_URL`, migrated here).
//!
//! What is real: the fan-out transaction, the `copy_mirrors` queue, the copier batches as the
//! engine's dispatcher runs them (batches of `BATCH` wallets, at most half the pool or
//! `MAX_BATCHES` at once, each one prepare transaction, the orders at once, one record statement),
//! the pool. What is simulated ([`BenchVenue`]): the futures side. `fund` runs one
//! ledger-like insert on the copier's transaction (so the transaction holds a connection as the
//! real margin transfer does); `place` waits `BENCH_PLACE_MS` (default 1 ms) for the futures
//! engine round trip; the other reads are answered from memory.
//!
//! Knobs: `BENCH_COPIERS` (1000), `BENCH_FILLS` (20, after 2 warm-up fills), `BENCH_PLACE_MS`
//! (1), `BENCH_POOL` (20, `DbOptions` default), `BENCH_FAILING` (0: copiers whose margin
//! transfer fails with a database error that aborts the transaction, to measure the cost of the
//! batch splitting down to them; their copies must end `failed` after the retries, every other
//! copy `placed`). Exits non-zero when the p99 exceeds 200 ms.

#![allow(
    missing_docs,
    clippy::print_stdout,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::unwrap_used,
    clippy::expect_used
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use oxb_kernel_core::paging::{Page, PageInput};
use oxb_kernel_core::{AppError, SystemClock, ids};
use oxb_kernel_db::{Db, DbOptions, Tx};
use oxb_kernel_http::Guards;
use oxb_mod_copytrading::app::{
    Audit, BATCH, CopierBook, CopyAccounts, CopyOrder, CopyPlaced, DayFacts, DeskBalance,
    DeskCanceled, DeskOrder, DeskOrderRequest, DeskPlaced, DeskPosition, LeadDesk, LeadEligibility,
    LeadFacts, MAX_BATCHES, MirrorEngine, MirrorVenue, StaffAction, StatsSource, UseCases,
    VenueFill, VenueMarket,
};
use oxb_mod_copytrading::domain::mirror::{MarketRules, Side};
use oxb_mod_copytrading::infra::mirrors::CursorRow;
use rust_decimal::Decimal;
use uuid::Uuid;

/// CPY-24: p99 lead fill to mirrored order accepted.
const TARGET_P99: Duration = Duration::from_millis(200);
const SYMBOL: &str = "BTCUSDT";

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

struct BenchVenue {
    asset: Uuid,
    place_delay: Duration,
    /// Wallets whose `fund` fails and aborts the transaction (CPY-23 isolation).
    failing: std::collections::HashSet<Uuid>,
    /// The last seq of the lead stream the bench published.
    head: AtomicI64,
}

#[async_trait]
impl MirrorVenue for BenchVenue {
    async fn lead_fills(
        &self,
        _account: Uuid,
        cursors: &[CursorRow],
        _limit: i64,
    ) -> Result<Vec<VenueFill>, AppError> {
        let last = cursors.first().map_or(0, |c| c.last_seq);
        let head = self.head.load(Ordering::SeqCst);
        Ok(((last + 1)..=head)
            .map(|seq| VenueFill {
                shard: 0,
                seq,
                event_index: 0,
                maker: false,
                symbol: SYMBOL.to_owned(),
                side: Side::Buy,
                quantity: Decimal::ONE,
                price: Decimal::from(50_000),
                at: chrono::Utc::now(),
            })
            .collect())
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
        }))
    }

    async fn leverage(&self, _account: Uuid, _symbol: &str) -> Result<Option<u32>, AppError> {
        Ok(Some(10))
    }

    async fn balance(&self, _account: Uuid, _asset: Uuid) -> Result<i128, AppError> {
        Ok(1_000_000_000_000)
    }

    async fn free(&self, _account: Uuid, _asset: Uuid) -> Result<i128, AppError> {
        Ok(0)
    }

    async fn unrealized(&self, _account: Uuid) -> Result<i128, AppError> {
        Ok(0)
    }

    async fn position(&self, _account: Uuid, _symbol: &str) -> Result<Decimal, AppError> {
        Ok(Decimal::ZERO)
    }

    async fn funds(&self, _tx: &mut Tx<'_>, _wallet: Uuid, _asset: Uuid) -> Result<i128, AppError> {
        Ok(1_000_000_000)
    }

    async fn fund(
        &self,
        tx: &mut Tx<'_>,
        wallet: Uuid,
        _asset: Uuid,
        amount: i128,
        key: &str,
    ) -> Result<(), AppError> {
        if self.failing.contains(&wallet) {
            // a database error aborts the transaction, as a broken ledger account would
            let e = sqlx::query("SELECT 1 / 0")
                .execute(tx.executor())
                .await
                .expect_err("division by zero");
            return Err(AppError::internal(e));
        }
        // one ledger-like write on the copier's transaction
        sqlx::query(
            "INSERT INTO bench_ledger (wallet_id, key, amount) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        )
        .bind(wallet)
        .bind(key)
        .bind(i64::try_from(amount).unwrap_or(i64::MAX))
        .execute(tx.executor())
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn sweep(&self, _wallet: Uuid, _asset: Uuid, _key: &str) -> Result<(), AppError> {
        Ok(())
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

    async fn place(&self, _order: &CopyOrder) -> Result<CopyPlaced, AppError> {
        tokio::time::sleep(self.place_delay).await;
        Ok(CopyPlaced {
            order_id: 1,
            answered: true,
            status: "filled".to_owned(),
            executed: Decimal::new(2, 2),
        })
    }
}

struct NoEligibility;

#[async_trait]
impl LeadEligibility for NoEligibility {
    async fn facts(&self, _member: Uuid) -> Result<LeadFacts, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
}

struct NoStats;

#[async_trait]
impl StatsSource for NoStats {
    async fn daily_facts(&self, _: Uuid) -> Result<Vec<DayFacts>, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn equity(&self, _: Uuid) -> Result<i64, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn copier_book(&self, _: Uuid) -> Result<CopierBook, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
}

struct NoDesk;

#[async_trait]
impl LeadDesk for NoDesk {
    async fn settlement(&self) -> Result<(Uuid, u32), AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn balance(&self, _: Uuid, _: Uuid) -> Result<DeskBalance, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn transfer(
        &self,
        _: &mut Tx<'_>,
        _: Uuid,
        _: Uuid,
        _: Uuid,
        _: i64,
        _: bool,
        _: &str,
    ) -> Result<(), AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn place(&self, _: Uuid, _: DeskOrderRequest, _: &str) -> Result<DeskPlaced, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn cancel(&self, _: Uuid, _: i64) -> Result<DeskPlaced, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn cancel_all(&self, _: Uuid, _: Option<String>) -> Result<DeskCanceled, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn set_leverage(
        &self,
        _: Uuid,
        _: &str,
        _: u32,
        _: &str,
    ) -> Result<DeskPosition, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn positions(&self, _: Uuid, _: Option<&str>) -> Result<Vec<DeskPosition>, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn open_orders(
        &self,
        _: Uuid,
        _: Option<&str>,
        _: &PageInput,
    ) -> Result<Page<DeskOrder>, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn order_history(
        &self,
        _: Uuid,
        _: Option<&str>,
        _: &PageInput,
    ) -> Result<Page<DeskOrder>, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
}

struct NoAudit;

#[async_trait]
impl Audit for NoAudit {
    async fn record(&self, _: &mut Tx<'_>, _: StaffAction) -> Result<(), AppError> {
        Err(AppError::internal("not used by the bench"))
    }
}

struct NoAccounts;

#[async_trait]
impl CopyAccounts for NoAccounts {
    async fn settlement_asset(&self) -> Result<Uuid, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn held(&self, _: Uuid, _: Uuid) -> Result<(i128, i128), AppError> {
        Ok((0, 0))
    }
    async fn fund(
        &self,
        _: &mut Tx<'_>,
        _: Uuid,
        _: Uuid,
        _: Uuid,
        _: i64,
        _: &str,
    ) -> Result<(), AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn available(&self, _: &mut Tx<'_>, _: Uuid, _: Uuid) -> Result<i128, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn refund(
        &self,
        _: &mut Tx<'_>,
        _: Uuid,
        _: Uuid,
        _: Uuid,
        _: i64,
        _: &str,
    ) -> Result<(), AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn open_positions(&self, _: &mut Tx<'_>, _: Uuid) -> Result<i64, AppError> {
        Err(AppError::internal("not used by the bench"))
    }
    async fn close_positions(&self, _: &mut Tx<'_>, _: Uuid) -> Result<(), AppError> {
        Err(AppError::internal("not used by the bench"))
    }
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    let i = ((sorted.len() as f64 * p).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[i]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

async fn seed(db: &Db, portfolio: Uuid, asset: Uuid, copiers: usize) -> Vec<Uuid> {
    let pool = db.pool();
    sqlx::query("CREATE TABLE IF NOT EXISTS bench_ledger (wallet_id UUID NOT NULL, key TEXT NOT NULL, amount BIGINT NOT NULL, PRIMARY KEY (wallet_id, key))")
        .execute(pool)
        .await
        .expect("bench ledger");
    sqlx::query("INSERT INTO copy_lead_portfolios (id, member_id, nickname) VALUES ($1, $2, $3)")
        .bind(portfolio)
        .bind(ids::new())
        .bind(format!("bench{}", &portfolio.simple().to_string()[..12]))
        .execute(pool)
        .await
        .expect("portfolio");
    let wallets: Vec<Uuid> = (0..copiers).map(|_| ids::new()).collect();
    for chunk in wallets.chunks(500) {
        let copier_ids: Vec<Uuid> = chunk.iter().map(|_| ids::new()).collect();
        sqlx::query(
            "INSERT INTO copy_wallets (id, copier_id, portfolio_id, asset_id, mode, fixed_margin, leverage, invested, high_water_mark)
             SELECT w, c, $3, $4, 'fixed_amount', 100000000, 10, 1000000000, 1000000000
             FROM UNNEST($1::uuid[], $2::uuid[]) AS t(w, c)",
        )
        .bind(chunk)
        .bind(&copier_ids)
        .bind(portfolio)
        .bind(asset)
        .execute(pool)
        .await
        .expect("wallets");
    }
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
    let mut opts = DbOptions::new(url);
    opts.max_connections = env("BENCH_POOL", opts.max_connections);
    opts.min_connections = opts.max_connections;
    let pool_size = opts.max_connections;
    let db = Db::connect_lazy(&opts).expect("BENCH_DATABASE_URL");
    oxb_kernel_db::migrate_up(&db).await.expect("migrate");

    let portfolio = ids::new();
    let asset = ids::new();
    let wallets = seed(&db, portfolio, asset, copiers).await;
    let venue = Arc::new(BenchVenue {
        asset,
        place_delay: Duration::from_millis(place_ms),
        failing: wallets.iter().take(failing).copied().collect(),
        head: AtomicI64::new(0),
    });
    let clock = Arc::new(SystemClock);
    let cases = Arc::new(UseCases::new(
        db.clone(),
        clock.clone(),
        Arc::new(NoEligibility),
        Arc::new(NoAccounts),
        Arc::new(NoDesk),
        Arc::new(NoStats),
        Arc::new(Guards::new()),
        Arc::new(NoAudit),
    ));
    let engine = Arc::new(MirrorEngine::new(
        db.clone(),
        clock,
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
        let done = Arc::new(std::sync::Mutex::new(Vec::with_capacity(copiers)));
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
    let (wrong_ok, wrong_failing): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE NOT wallet_id = ANY($2) AND status <> 'placed'), \
         count(*) FILTER (WHERE wallet_id = ANY($2) AND status <> 'failed') \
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
        "every copy of a failing copier ended `failed`"
    );

    all.sort();
    totals.sort();
    fan_times.sort();
    let p50 = percentile(&all, 0.50);
    let p99 = percentile(&all, 0.99);
    println!(
        "CPY-24 mirroring latency: {copiers} copiers ({failing} failing), {fills} fills, pool {pool_size}, place {place_ms} ms"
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
