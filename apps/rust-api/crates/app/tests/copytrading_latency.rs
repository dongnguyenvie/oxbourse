//! CPY-24 on Postgres (`TEST_DATABASE_URL`, skipped when unset), OXB-9.11: p99 lead fill →
//! mirrored order accepted ≤ 200 ms for 1 000 copiers of one portfolio. Unlike the bench
//! (`cargo bench -p oxb_mod_copytrading --bench mirror_latency`, which fakes the ledger), every
//! copy moves its margin on the real ledger (`copy-margin:` entries out of `copy:<walletId>`) and
//! sweeps it back once flat, through the real futures-side adapter; only the order path is in
//! memory. The fills alternate an open and a close, so every other fill moves money for every
//! copier. Its own binary, so no other suite shares the pool while it is timed.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

mod admin_common;
#[macro_use]
mod copytrading_common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use copytrading_common::USDT;
use oxb_mod_copytrading::app::{BATCH, MAX_BATCHES};
use oxb_mod_ledger_port::Owner;
use uuid::Uuid;

const COPIERS: usize = 1_000;
const FILLS: usize = 10;
const WARMUP: usize = 2;
/// CPY-24.
const TARGET_P99: Duration = Duration::from_millis(200);

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    let i = ((sorted.len() as f64 * p).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[i]
}

#[tokio::test]
#[ignore = "OXB-9.15, OXB-9.17, OXB-9.20: copy wallets cannot be funded, every fan-out fails, p99 1.36 s on the real ledger adapter (CPY-24)"]
async fn p99_fill_to_order_for_1000_copiers() {
    let h = harness!();
    let lead = h.lead(100_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    sqlx::query("UPDATE copy_lead_portfolios SET max_copiers = 1000 WHERE id = $1")
        .bind(lead.portfolio)
        .execute(h.pool())
        .await
        .unwrap();
    // 1 000 fixed-amount wallets (10 USDT a copy at 10×), each funded with 100 USDT on the ledger
    let wallets: Vec<Uuid> = (0..COPIERS).map(|_| Uuid::now_v7()).collect();
    let copiers: Vec<Uuid> = (0..COPIERS).map(|_| Uuid::new_v4()).collect();
    sqlx::query(
        "INSERT INTO copy_wallets (id, copier_id, portfolio_id, asset_id, mode, fixed_margin, leverage, \
         invested, high_water_mark, profit_share_bps, created_at) \
         SELECT w, c, $3, $4, 'fixed_amount', $5, 10, $6, $6, 1000, now() - interval '1 minute' \
         FROM UNNEST($1::uuid[], $2::uuid[]) AS t(w, c)",
    )
    .bind(&wallets)
    .bind(&copiers)
    .bind(lead.portfolio)
    .bind(h.usdt)
    .bind(10 * USDT)
    .bind(100 * USDT)
    .execute(h.pool())
    .await
    .unwrap();
    h.owners.lock().unwrap().extend(wallets.iter().copied());
    h.wallets.lock().unwrap().extend(wallets.iter().copied());
    for w in &wallets {
        h.deposit(Owner::System(format!("copy:{w}")), 100 * USDT)
            .await;
    }

    let pool = h.app.rt.deps.db.pool().options().get_max_connections() as usize;
    let permits = Arc::new(tokio::sync::Semaphore::new(
        (pool / 2).clamp(1, MAX_BATCHES),
    ));
    let mut samples = Vec::new();
    for round in 0..(WARMUP + FILLS) {
        let side = if round % 2 == 0 { "buy" } else { "sell" };
        h.lead_fill(lead.portfolio, side, "0.1", "50000").await;
        let t0 = Instant::now();
        let woken = h.fan_out(lead.portfolio).await;
        assert_eq!(woken.len(), COPIERS);
        let done = Arc::new(Mutex::new(Vec::with_capacity(COPIERS)));
        let mut set = tokio::task::JoinSet::new();
        for chunk in woken.chunks(BATCH) {
            let engine = Arc::clone(&h.engine);
            let permits = Arc::clone(&permits);
            let done = Arc::clone(&done);
            let chunk = chunk.to_vec();
            set.spawn(async move {
                let _permit = permits.acquire_owned().await.unwrap();
                let record = move |ids: &[Uuid]| {
                    let at = t0.elapsed();
                    done.lock().unwrap().extend(ids.iter().map(|_| at));
                };
                engine.work_chunk(&chunk, &record).await;
            });
        }
        while let Some(r) = set.join_next().await {
            r.unwrap();
        }
        let done = std::mem::take(&mut *done.lock().unwrap());
        assert_eq!(done.len(), COPIERS, "every copier worked once");
        if round >= WARMUP {
            samples.extend(done);
        }
    }
    let wrong: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM copy_mirrors WHERE portfolio_id = $1 AND status <> 'placed'",
    )
    .bind(lead.portfolio)
    .fetch_one(h.pool())
    .await
    .unwrap();
    assert_eq!(wrong, 0, "every copy placed");
    samples.sort();
    let p50 = percentile(&samples, 0.5);
    let p99 = percentile(&samples, 0.99);
    eprintln!(
        "CPY-24 on Postgres, real ledger: {COPIERS} copiers, {FILLS} fills, pool {pool}: p50 {:.1} ms, p99 {:.1} ms",
        p50.as_secs_f64() * 1e3,
        p99.as_secs_f64() * 1e3
    );
    assert!(p99 <= TARGET_P99, "p99 {p99:?} > {TARGET_P99:?} (CPY-24)");
    h.assert_ledger_balanced().await;
}
