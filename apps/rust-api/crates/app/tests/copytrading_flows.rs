//! OXB-9.11 suites of the copytrading engine on Postgres (`TEST_DATABASE_URL`, skipped when
//! unset): the mirroring engine (CPY-20..CPY-28, CPY-74) on the real ledger with the order path in
//! memory ([`copytrading_common::TestVenue`]), the profit share with its high-water mark
//! (CPY-30..CPY-34), the stats job (CPY-4, CPY-8) and the copier reads of CPY-44, CPY-45, CPY-76.
//! Every test ends with the money checks of `assert_ledger_balanced` on its own accounts.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

mod admin_common;
#[macro_use]
mod copytrading_common;

use std::sync::Mutex;

use chrono::{Duration, TimeZone, Utc};
use copytrading_common::{Behaviour, H, USDT, dec, uuid_of};
use oxb_mod_copytrading::app::BATCH;
use oxb_mod_copytrading::domain::mirror::Side;
use oxb_mod_ledger_port::Owner;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

/// A fixed-amount follow: `amount` and `margin` in USDT, leverage `lev`.
async fn follow_amount(
    h: &H,
    copier: &copytrading_common::Member,
    p: Uuid,
    amount: i64,
    margin: i64,
    lev: i32,
) -> Uuid {
    let w = h
        .follow(
            copier,
            p,
            json!({"amount": (amount * USDT).to_string(), "mode": "fixed_amount",
                   "fixedMargin": (margin * USDT).to_string(), "leverage": lev}),
        )
        .await;
    uuid_of(&w["id"])
}

// ---- mirroring: sizing, money, reads --------------------------------------------------------

/// CPY-11, CPY-21, CPY-26, CPY-28: a fixed-ratio and a fixed-amount copier follow an open, a
/// partial reduction and the close of the lead; the margin moves out of `copy:<walletId>` before
/// each opening order and back once flat; `listMyCopyMirrors` shows the copies (CPY-44).
#[tokio::test]
async fn mirrors_fixed_ratio_and_fixed_amount() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let a = h.member(2_000).await;
    let b = h.member(2_000).await;
    let wa = h.follow_ratio(&a, lead.portfolio, 1_000).await;
    let wb = follow_amount(&h, &b, lead.portfolio, 500, 100, 10).await;
    assert_eq!(h.funds(wa).await, 1_000 * USDT);
    assert_eq!(h.available(&Owner::Member(a.id)).await, 1_000 * USDT);

    // open: the lead buys 1 at 50 000 from flat
    let seq = h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    let mut woken = h.mirror(lead.portfolio).await;
    woken.sort();
    let mut both = vec![wa, wb];
    both.sort();
    assert_eq!(woken, both);
    let key = format!("perp:{}:{seq}:0:t", h.shard);
    let oa = h.venue.orders_of(wa);
    assert_eq!(oa.len(), 1);
    assert_eq!(oa[0].quantity, dec("0.1"), "1 × 1 000 / 10 000");
    assert_eq!(
        oa[0].limit_price,
        dec("50250"),
        "50 bps above the lead's price"
    );
    assert_eq!(oa[0].side, Side::Buy);
    assert!(!oa[0].reduce_only);
    assert_eq!(oa[0].key, format!("copy:{key}:o"));
    let ob = h.venue.orders_of(wb);
    assert_eq!(ob[0].quantity, dec("0.02"), "100 USDT × 10 at 50 000");
    // the margin and fee at the limit price left the funds account (CPY-28)
    let margin_a = 505_012_500; // 0.1 × 50 250 / 10 + 5 bps fee
    assert_eq!(h.available(&Owner::Member(wa)).await, margin_a);
    assert_eq!(h.funds(wa).await, 1_000 * USDT - margin_a);
    let ca = h.copies(wa).await;
    assert_eq!(ca.len(), 1);
    assert_eq!(ca[0].lead_fill_key, key);
    assert_eq!(ca[0].status, "placed");
    assert_eq!(ca[0].open_quantity.as_deref().map(dec), Some(dec("0.1")));
    // the leverage of a copy opened from flat is set first
    assert!(
        h.venue
            .leverages
            .lock()
            .unwrap()
            .contains(&(wa, h.symbol.clone(), 10))
    );

    // a reduction of half: each copy halves, reduce-only
    h.lead_fill(lead.portfolio, "sell", "0.5", "51000").await;
    h.mirror(lead.portfolio).await;
    let oa = h.venue.orders_of(wa);
    assert_eq!(oa.len(), 2);
    assert!(oa[1].reduce_only);
    assert_eq!((oa[1].side, oa[1].quantity), (Side::Sell, dec("0.05")));
    assert_eq!(oa[1].limit_price, dec("50745"), "50 bps below");
    assert_eq!(h.venue.orders_of(wb)[1].quantity, dec("0.01"));
    assert_eq!(h.venue.position(wa, &h.symbol), dec("0.05"));

    // the lead closes: each copy closes whole, then its free funds return to its funds account
    h.lead_fill(lead.portfolio, "sell", "0.5", "51000").await;
    h.mirror(lead.portfolio).await;
    assert_eq!(h.venue.position(wa, &h.symbol), dec("0"));
    assert_eq!(h.venue.position(wb, &h.symbol), dec("0"));
    assert_eq!(h.available(&Owner::Member(wa)).await, 0);
    assert_eq!(
        h.funds(wa).await,
        1_000 * USDT,
        "nothing realized in memory"
    );
    for w in [wa, wb] {
        let c = h.copies(w).await;
        assert_eq!(c.len(), 3);
        assert!(c.iter().all(|c| c.status == "placed"), "{c:?}");
        assert!(c[1].open_quantity.is_none() && c[1].reduce_quantity.is_some());
    }

    // listMyCopyMirrors: newest first, never the lead's price or equity (CPY-44)
    let r = h
        .call("GET", "/v1/copy/follows/me/mirrors?first=2", &a.token, None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let rows = r.body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(r.body["pageInfo"]["hasNextPage"], true);
    assert_eq!(rows[0]["walletId"], wa.to_string());
    assert_eq!(rows[0]["portfolioId"], lead.portfolio.to_string());
    assert_eq!(rows[0]["symbol"], h.symbol);
    assert_eq!(rows[0]["leadSide"], "sell");
    assert_eq!(rows[0]["status"], "placed");
    assert_eq!(
        dec(rows[0]["reduceQuantity"].as_str().unwrap()),
        dec("0.05")
    );
    assert!(rows[0]["openQuantity"].is_null());
    for field in [
        "leadPrice",
        "price",
        "leadEquity",
        "leadQuantity",
        "copierId",
    ] {
        assert!(rows[0].get(field).is_none(), "{field} is never shown");
    }
    let after = r.body["pageInfo"]["endCursor"].as_str().unwrap();
    let r = h
        .call(
            "GET",
            &format!(
                "/v1/copy/follows/me/mirrors?first=2&after={after}&portfolioId={}",
                lead.portfolio
            ),
            &a.token,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let rows = r.body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["leadSide"], "buy");
    assert_eq!(dec(rows[0]["openQuantity"].as_str().unwrap()), dec("0.1"));
    // b sees only its own copies
    let r = h
        .call("GET", "/v1/copy/follows/me/mirrors", &b.token, None)
        .await;
    assert!(
        r.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["walletId"] == wb.to_string())
    );
    let r = h
        .call("GET", "/v1/copy/follows/me/mirrors?first=0", &b.token, None)
        .await;
    assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"));
    let r = h
        .call(
            "GET",
            "/v1/copy/follows/me/mirrors?after=zzz",
            &b.token,
            None,
        )
        .await;
    assert_eq!((r.status, r.code()), (400, "INVALID_CURSOR"));
    h.assert_ledger_balanced().await;
}

/// CPY-22, CPY-27: a fill is fanned out once per wallet, even when fanned out again from a reset
/// cursor, and a copy worked again never places its order twice (the order key is the lead
/// fill's). A fill before the wallet existed is not copied (CPY-26).
#[tokio::test]
async fn fan_out_and_work_are_idempotent() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    // a fill before anyone follows
    let early = h.next_seq();
    h.trade(
        lead.portfolio,
        Uuid::new_v4(),
        &h.symbol,
        "buy",
        "1",
        "50000",
        0,
        0,
        Utc::now() - Duration::minutes(5),
        early,
    )
    .await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let c = h.member(1_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    assert!(
        h.fan_out(lead.portfolio).await.is_empty(),
        "a fill older than the wallet"
    );
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    assert_eq!(h.fan_out(lead.portfolio).await, vec![w]);
    assert!(
        h.fan_out(lead.portfolio).await.is_empty(),
        "the cursor moved"
    );
    // a replay of the stream from its start writes no second copy
    sqlx::query("DELETE FROM copy_mirror_cursors WHERE portfolio_id = $1")
        .bind(lead.portfolio)
        .execute(h.pool())
        .await
        .unwrap();
    assert!(h.fan_out(lead.portfolio).await.is_empty());
    assert_eq!(h.copies(w).await.len(), 1);
    h.work(&[w]).await;
    h.work(&[w]).await;
    assert!(!h.engine.work(w).await.unwrap(), "nothing pending");
    assert_eq!(h.venue.orders_of(w).len(), 1);
    // the copy left pending again (a crash after the order) places with the same key: the venue
    // answers the first order (XAP-2)
    sqlx::query("UPDATE copy_mirrors SET status = 'pending' WHERE wallet_id = $1")
        .bind(w)
        .execute(h.pool())
        .await
        .unwrap();
    h.work(&[w]).await;
    assert_eq!(
        h.venue.orders_of(w).len(),
        1,
        "one order per (fill, copier)"
    );
    assert_eq!(h.copies(w).await[0].status, "placed");
    h.assert_ledger_balanced().await;
}

/// The `copy-margin` ledger entries of a wallet (CPY-28), by idempotency key.
async fn margin_entries(h: &H, wallet: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT idempotency_key FROM ledger_entries WHERE idempotency_key LIKE $1 ORDER BY created_at",
    )
    .bind(format!("copy-margin:{wallet}:%"))
    .fetch_all(h.pool())
    .await
    .unwrap()
}

/// Asserts the one margin entry of `wallet` for the lead fill `key` is keyed
/// `copy-margin:<walletId>:<leadFillKey>:<amount>` (CPY-28).
/// Works `wallet`'s chunk until the venue has accepted `orders` orders of it in all, then drops
/// the batch in flight, as a stopped process would. It waits on the venue, not on a clock, so a
/// loaded machine does not cancel the batch before its order is sent.
async fn cancel_once_accepted(h: &H, wallet: Uuid, orders: usize) {
    let chunk = [wallet];
    let run = h.engine.work_chunk(&chunk, &|_| {});
    tokio::pin!(run);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while h.venue.orders_of(wallet).len() < orders {
        assert!(
            std::time::Instant::now() < deadline,
            "the venue never accepted the order"
        );
        tokio::select! {
            () = &mut run => panic!("the batch ended before it was cancelled"),
            () = tokio::time::sleep(std::time::Duration::from_millis(20)) => {}
        }
    }
}

async fn assert_one_margin(h: &H, wallet: Uuid, key: &str) {
    let entries = margin_entries(h, wallet).await;
    assert_eq!(entries.len(), 1, "one margin move: {entries:?}");
    let prefix = format!("copy-margin:{wallet}:{key}:");
    let amount = entries[0]
        .strip_prefix(&prefix)
        .unwrap_or_else(|| panic!("{entries:?}"));
    assert!(amount.parse::<i64>().unwrap() > 0, "{entries:?}");
}

/// CPY-22, CPY-27, CPY-28 (OXB-9.23): an order accepted whose answer is lost (the order path
/// answers a server error after placing it) leaves its copy pending; the copy worked again places
/// the plan written with its margin move, not one sized again from the wallet's new position, so
/// its order key meets the same payload: one order, one margin entry, the copy `placed`.
#[tokio::test]
async fn an_accepted_order_whose_answer_is_lost_replays_its_plan() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let c = h.member(2_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;

    // the opening order is accepted, its answer lost: the try is counted, the copy stays
    // pending with its plan, and the next try of the batch meets the order under its key
    h.venue.behave(w, Behaviour::AcceptThenFail);
    let seq = h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    let open_key = format!("perp:{}:{seq}:0:t", h.shard);
    assert_eq!(h.mirror(lead.portfolio).await, vec![w]);
    let copy = &h.copies(w).await[0];
    assert_eq!(
        (copy.status.as_str(), copy.attempts),
        ("placed", 2),
        "{copy:?}"
    );
    assert_eq!(copy.open_quantity.as_deref().map(dec), Some(dec("0.1")));
    assert_eq!(
        h.venue.orders_of(w).len(),
        1,
        "the order is not placed twice"
    );
    assert_one_margin(&h, w, &open_key).await;
    let planned: bool =
        sqlx::query_scalar("SELECT plan IS NOT NULL FROM copy_mirrors WHERE wallet_id = $1")
            .bind(w)
            .fetch_one(h.pool())
            .await
            .unwrap();
    assert!(planned, "the plan is written with the margin move");

    // a reduction whose answer is lost: the position it halved would size another reduction
    // (0.025) under the same key, which the order path answers IDEMPOTENCY_CONFLICT
    h.lead_fill(lead.portfolio, "sell", "0.5", "51000").await;
    assert_eq!(h.mirror(lead.portfolio).await, vec![w]);
    let copies = h.copies(w).await;
    assert_eq!(
        copies[1].status, "placed",
        "no IDEMPOTENCY_CONFLICT: {copies:?}"
    );
    assert_eq!(copies[1].attempts, 2);
    assert_eq!(
        copies[1].reduce_quantity.as_deref().map(dec),
        Some(dec("0.05"))
    );
    let o = h.venue.orders_of(w);
    assert_eq!(o.len(), 2, "one reduce order: {o:?}");
    assert!(o[1].reduce_only && o[1].quantity == dec("0.05"));
    assert_eq!(h.venue.position(w, &h.symbol), dec("0.05"));
    assert_one_margin(&h, w, &open_key).await;
    h.assert_ledger_balanced().await;
}

/// CPY-22, CPY-27, CPY-28 (OXB-9.23): a batch cancelled after its orders are accepted and
/// before their outcomes are recorded (the process stops) leaves its copies pending with their
/// plans; worked again, each places its plan under the same keys and ends `placed` with one
/// order and one margin entry.
#[tokio::test]
async fn a_batch_cancelled_after_its_orders_are_accepted_replays_its_plan() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let c = h.member(2_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;

    // an opening order accepted, then the batch is cancelled
    h.venue.behave(w, Behaviour::AcceptThenHang);
    let seq = h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    let open_key = format!("perp:{}:{seq}:0:t", h.shard);
    assert_eq!(h.fan_out(lead.portfolio).await, vec![w]);
    cancel_once_accepted(&h, w, 1).await;
    let copy = &h.copies(w).await[0];
    assert_eq!((copy.status.as_str(), copy.attempts), ("pending", 0));
    assert_eq!(h.venue.orders_of(w).len(), 1);
    assert_one_margin(&h, w, &open_key).await;
    h.venue.behave(w, Behaviour::Fill);
    h.work(&[w]).await;
    let copy = &h.copies(w).await[0];
    assert_eq!(copy.status, "placed", "{copy:?}");
    assert_eq!(
        h.venue.orders_of(w).len(),
        1,
        "the order is not placed twice"
    );
    assert_one_margin(&h, w, &open_key).await;

    // a reduction accepted, then the batch is cancelled: the position it halved would size
    // another reduction under the same key
    h.venue.behave(w, Behaviour::AcceptThenHang);
    h.lead_fill(lead.portfolio, "sell", "0.5", "51000").await;
    assert_eq!(h.fan_out(lead.portfolio).await, vec![w]);
    cancel_once_accepted(&h, w, 2).await;
    assert_eq!(
        h.venue.position(w, &h.symbol),
        dec("0.05"),
        "the reduction filled"
    );
    assert_eq!(h.copies(w).await[1].status, "pending");
    h.venue.behave(w, Behaviour::Fill);
    h.work(&[w]).await;
    let copies = h.copies(w).await;
    assert_eq!(
        copies[1].status, "placed",
        "no IDEMPOTENCY_CONFLICT: {copies:?}"
    );
    assert_eq!(
        copies[1].reduce_quantity.as_deref().map(dec),
        Some(dec("0.05"))
    );
    let o = h.venue.orders_of(w);
    assert_eq!(o.len(), 2, "one reduce order: {o:?}");
    assert_eq!(h.venue.position(w, &h.symbol), dec("0.05"));
    assert_one_margin(&h, w, &open_key).await;
    h.assert_ledger_balanced().await;
}

/// CPY-21, CPY-27, CPY-74: below the lot or min notional, short of margin, a symbol outside
/// `allowedSymbols`, no lead balance, and an IOC filled short of its size are recorded on the copy;
/// the portfolio's own slippage cap prices the limits and is written on the copy.
#[tokio::test]
async fn skips_and_slippage() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    sqlx::query("UPDATE copy_lead_portfolios SET max_slippage_bps = 100 WHERE id = $1")
        .bind(lead.portfolio)
        .execute(h.pool())
        .await
        .unwrap();
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let tiny = h.member(10).await;
    let short = h.member(100).await;
    let slipped = h.member(2_000).await;
    let w_tiny = h.follow_ratio(&tiny, lead.portfolio, 1).await;
    let w_short = follow_amount(&h, &short, lead.portfolio, 50, 100, 10).await;
    let w_slip = h.follow_ratio(&slipped, lead.portfolio, 1_000).await;
    h.venue.behave(w_slip, Behaviour::Partial(5));
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    h.mirror(lead.portfolio).await;
    let t = &h.copies(w_tiny).await[0];
    assert_eq!(
        t.status, "skipped_min_notional",
        "1 USDT copies 0.0001: zero after the lot"
    );
    assert_eq!(t.slippage_bps, 100);
    assert_eq!(h.copies(w_short).await[0].status, "skipped_margin");
    assert_eq!(h.funds(w_short).await, 50 * USDT, "no margin moved");
    let s = &h.copies(w_slip).await[0];
    assert_eq!(s.status, "slippage_canceled");
    assert_eq!(
        h.venue.orders_of(w_slip)[0].limit_price,
        dec("50500"),
        "the portfolio's 100 bps"
    );
    assert!(h.venue.orders_of(w_tiny).is_empty() && h.venue.orders_of(w_short).is_empty());

    // a symbol outside allowedSymbols is skipped_symbol and wakes nobody
    sqlx::query("UPDATE copy_lead_portfolios SET allowed_symbols = '{OTHERUSDT}' WHERE id = $1")
        .bind(lead.portfolio)
        .execute(h.pool())
        .await
        .unwrap();
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    assert!(h.fan_out(lead.portfolio).await.is_empty());
    for w in [w_tiny, w_short, w_slip] {
        assert_eq!(h.copies(w).await[1].status, "skipped_symbol");
    }

    // a lead with no balance: a ratio copy cannot be sized
    let broke = h.lead(0).await;
    let c = h.member(1_000).await;
    let w = h.follow_ratio(&c, broke.portfolio, 500).await;
    h.lead_fill(broke.portfolio, "buy", "1", "50000").await;
    h.mirror(broke.portfolio).await;
    let r = &h.copies(w).await[0];
    assert_eq!(r.status, "skipped_margin");
    assert!(r.error.as_deref().unwrap().contains("balance"), "{r:?}");
    h.assert_ledger_balanced().await;
}

/// CPY-23, CPY-24, CPY-27: 120 wallets are worked in batches of at most 50; a wallet whose margin
/// transfer aborts its batch's transaction and one whose order path fails are isolated: their
/// errors are recorded on their own copies (retried, then `failed` after 5 attempts) while every
/// other copy is placed.
#[tokio::test]
async fn batches_of_fifty_and_failure_isolation() {
    let h = harness!();
    let lead = h.lead(10_000).await;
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
    let mut wallets = Vec::new();
    for _ in 0..120 {
        let c = h.member(1_000).await;
        wallets.push(h.follow_ratio(&c, lead.portfolio, 1_000).await);
    }
    let mut ordered = wallets.clone();
    ordered.sort();
    let aborting = ordered[70];
    let down = ordered[100];
    h.venue.abort_fund.lock().unwrap().insert(aborting);
    h.venue.behave(down, Behaviour::ServerError);
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    let woken = h.fan_out(lead.portfolio).await;
    assert_eq!(woken, ordered, "every wallet once, in a stable order");
    let groups = Mutex::new(Vec::new());
    for chunk in woken.chunks(BATCH) {
        h.engine
            .work_chunk(chunk, &|ids| groups.lock().unwrap().push(ids.len()))
            .await;
    }
    let groups = groups.into_inner().unwrap();
    // A batch whose transaction failed releases its row locks once its connection is cleaned up,
    // which a loaded machine can delay past the retry of its halves: those skip the still-locked
    // wallet (SKIP LOCKED) and leave its copy pending. In production housekeeping wakes every
    // wallet with a pending copy again (CPY-21); do the same here, on state, until none is left.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let mut pending = Vec::new();
        for w in &ordered {
            if h.copies(*w).await.iter().any(|c| c.status == "pending") {
                pending.push(*w);
            }
        }
        if pending.is_empty() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "copies still pending: {pending:?}"
        );
        h.engine.work_chunk(&pending, &|_| {}).await;
    }
    assert!(groups.iter().all(|g| *g <= BATCH), "{groups:?}");
    assert_eq!(
        groups[0], BATCH,
        "the first batch is recorded in one statement: {groups:?}"
    );
    // the two failing copies were retried alone, at once, until the fifth attempt failed them
    for w in &ordered {
        let c = &h.copies(*w).await[0];
        if *w == aborting || *w == down {
            assert_eq!(c.status, "failed", "{c:?}");
            assert_eq!(c.attempts, 5, "five attempts");
            assert!(c.error.as_deref().unwrap().starts_with("INTERNAL"), "{c:?}");
        } else {
            assert_eq!(c.status, "placed", "{w}: {c:?}");
        }
    }
    assert!(h.venue.orders_of(aborting).is_empty());
    // the failing wallets' funds stayed whole: the aborted margin moved nothing
    assert_eq!(h.funds(aborting).await, 1_000 * USDT);
    h.assert_ledger_balanced().await;
}

/// CPY-13, CPY-15, CPY-27, CPY-28: a control change reaches the copies fanned out after it; the
/// max loss stop stops the wallet, a copy already pending fails `COPY_NOT_ACTIVE`, the wallet is no
/// longer mirrored, and its unfollow returns what is left.
#[tokio::test]
async fn controls_and_the_max_loss_stop() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let c = h.member(1_000).await;
    let w = h
        .follow(&c, lead.portfolio,
            json!({"amount": (1_000 * USDT).to_string(), "mode": "fixed_ratio", "maxLossBps": 2_000}))
        .await;
    let w = uuid_of(&w["id"]);
    let r = h
        .call(
            "PATCH",
            &format!("/v1/copy/follows/{}", lead.portfolio),
            &c.token,
            Some(json!({"leverage": 20, "takeProfitBps": 1_000, "stopLossBps": 500})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        (
            r.body["wallet"]["leverage"].as_i64(),
            r.body["wallet"]["takeProfitBps"].as_i64()
        ),
        (Some(20), Some(1_000))
    );
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    h.mirror(lead.portfolio).await;
    let o = &h.venue.orders_of(w)[0];
    // 1 % of the margin at 20× is 0.05 % of the price
    assert_eq!(o.take_profit_price, Some(dec("50250")));
    assert_eq!(o.stop_loss_price, Some(dec("49875")));
    assert!(
        h.venue
            .leverages
            .lock()
            .unwrap()
            .contains(&(w, h.symbol.clone(), 20))
    );

    // a pending copy, then a loss of 25 % of the 1 000 invested
    h.lead_fill(lead.portfolio, "sell", "1", "50000").await;
    assert_eq!(h.fan_out(lead.portfolio).await, vec![w]);
    h.pnl(w, -250 * USDT).await;
    h.engine.housekeep().await.unwrap();
    let (status, _, _) = h.wallet_status(w).await;
    assert_eq!(status, "stopped");
    let r = h
        .call(
            "GET",
            &format!("/v1/copy/follows/{}", lead.portfolio),
            &c.token,
            None,
        )
        .await;
    assert_eq!(r.body["wallet"]["status"], "stopped");
    assert_eq!(r.body["wallet"]["stopReason"], "max_loss");
    h.work(&[w]).await;
    let last = h.copies(w).await.pop().unwrap();
    assert_eq!(last.status, "failed");
    assert!(last.error.unwrap().starts_with("COPY_NOT_ACTIVE"));
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    assert!(
        h.fan_out(lead.portfolio).await.is_empty(),
        "a stopped wallet is not mirrored"
    );
    let r = h
        .call(
            "PATCH",
            &format!("/v1/copy/follows/{}", lead.portfolio),
            &c.token,
            Some(json!({"leverage": 5})),
        )
        .await;
    assert_eq!((r.status, r.code()), (409, "COPY_NOT_ACTIVE"));
    // the copy position is still held in memory: flatten it so the unfollow can close
    h.venue.positions.lock().unwrap().clear();
    let r = h
        .call(
            "POST",
            &format!("/v1/copy/follows/{}/unfollow", lead.portfolio),
            &c.token,
            Some(json!({"closePositions": true})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["wallet"]["status"], "closed");
    assert_eq!(
        h.available(&Owner::Member(c.id)).await,
        750 * USDT,
        "what is left came back"
    );
    h.assert_ledger_balanced().await;
}

// ---- profit share --------------------------------------------------------------------------

/// The tick of the daily settlement `k` days after today's (00:00 UTC; the ledger's partitions
/// are near now), and the period it settles: the UTC day before it.
fn tick(k: i64) -> chrono::DateTime<Utc> {
    let today = Utc::now().date_naive().and_hms_opt(0, 0, 30).unwrap();
    Utc.from_utc_datetime(&today) + Duration::days(k)
}

fn period(k: i64) -> String {
    (tick(k) - Duration::days(1))
        .date_naive()
        .format("%Y-%m-%d")
        .to_string()
}

/// CPY-30..CPY-34, CPY-45, CPY-76: the share is the wallet's rate snapshot × profit above the
/// high-water mark; a loss pays nothing and must be recovered before a new share; a period is paid
/// once; the close of the wallet settles last, then refunds; the lead earns into their own futures
/// wallet; the reads show the settlements and the shares paid.
#[tokio::test]
async fn profit_share_with_a_high_water_mark() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    let c = h.member(2_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    // the portfolio's rate moves to 20 %: the wallet keeps the 10 % it followed at
    let r = h
        .call(
            "PATCH",
            "/v1/copy/lead-portfolios/me",
            &lead.member.token,
            Some(json!({"profitShareBps": 2_000})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let late = h.member(2_000).await;
    let w_late = h.follow_ratio(&late, lead.portfolio, 1_000).await;

    let lead_paid = || async { h.available(&Owner::Member(lead.member.id)).await };
    // day 1: +200 → 20 paid, mark 1 180
    h.pnl(w, 200 * USDT).await;
    h.pnl(w_late, 100 * USDT).await;
    h.clock.set(tick(1));
    h.cases.run_settle_profit_shares().await.unwrap();
    assert_eq!(h.funds(w).await, 1_180 * USDT);
    assert_eq!(h.wallet_status(w).await.2, 1_180 * USDT);
    assert_eq!(
        h.funds(w_late).await,
        1_080 * USDT,
        "20 % of the late wallet's 100"
    );
    assert_eq!(lead_paid().await, 40 * USDT);
    // the same tick again pays nothing (one settlement per period, LED-20)
    h.cases.run_settle_profit_shares().await.unwrap();
    assert_eq!(lead_paid().await, 40 * USDT);
    // day 2: −300: no share, the mark stays
    h.pnl(w, -300 * USDT).await;
    h.clock.set(tick(2));
    h.cases.run_settle_profit_shares().await.unwrap();
    assert_eq!(h.wallet_status(w).await.2, 1_180 * USDT);
    // day 3: +200 (1 080 < 1 180): still below the mark
    h.pnl(w, 200 * USDT).await;
    h.clock.set(tick(3));
    h.cases.run_settle_profit_shares().await.unwrap();
    assert_eq!(h.funds(w).await, 1_080 * USDT);
    // day 4: +220 → 1 300, 120 above the mark → 12
    h.pnl(w, 220 * USDT).await;
    h.clock.set(tick(4));
    h.cases.run_settle_profit_shares().await.unwrap();
    assert_eq!(h.funds(w).await, 1_288 * USDT);
    assert_eq!(h.wallet_status(w).await.2, 1_288 * USDT);
    assert_eq!(lead_paid().await, 52 * USDT);
    let rows: Vec<(String, i32, i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT period, rate_bps, hwm_before, profit, share, hwm_after FROM copy_profit_shares \
         WHERE wallet_id = $1 ORDER BY created_at",
    )
    .bind(w)
    .fetch_all(h.pool())
    .await
    .unwrap();
    assert_eq!(
        rows,
        vec![
            (
                period(1),
                1_000,
                1_000 * USDT,
                200 * USDT,
                20 * USDT,
                1_180 * USDT
            ),
            (
                period(4),
                1_000,
                1_180 * USDT,
                120 * USDT,
                12 * USDT,
                1_288 * USDT
            ),
        ]
    );

    // the copier's reads (CPY-45, CPY-76)
    let r = h
        .call("GET", "/v1/copy/profit-shares/me", &c.token, None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let d = r.body["data"].as_array().unwrap();
    assert_eq!(d.len(), 2);
    assert_eq!(d[0]["period"], period(4), "newest first");
    assert_eq!(
        (d[0]["share"].as_str(), d[0]["profit"].as_str()),
        (Some("12000000"), Some("120000000"))
    );
    assert_eq!(d[0]["rateBps"], 1_000);
    assert_eq!(d[0]["portfolioNickname"], lead.nickname);
    let r = h
        .call(
            "GET",
            &format!("/v1/copy/follows/{}", lead.portfolio),
            &c.token,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["wallet"]["profitSharesPaid"], "32000000");
    assert_eq!(r.body["wallet"]["equity"], "1288000000");
    assert_eq!(r.body["wallet"]["realizedPnl"], "288000000");
    assert_eq!(r.body["wallet"]["roiBps"], 2_880);
    // the lead's side: both copiers' settlements, no copier identity (CPY-4)
    let r = h
        .call(
            "GET",
            "/v1/copy/profit-shares/me?role=lead",
            &lead.member.token,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let d = r.body["data"].as_array().unwrap();
    assert_eq!(d.len(), 3);
    for row in d {
        assert!(
            row.get("copierId").is_none() && row.get("copier").is_none(),
            "{row}"
        );
    }
    let r = h
        .call("GET", "/v1/copy/profit-shares/me?role=boss", &c.token, None)
        .await;
    assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"));

    // unfollow at the mark: the close settles nothing, every unit returns
    let r = h
        .call(
            "POST",
            &format!("/v1/copy/follows/{}/unfollow", lead.portfolio),
            &c.token,
            Some(json!({"closePositions": true})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["wallet"]["status"], "closed");
    assert_eq!(r.body["wallet"]["equity"], "0");
    assert!(r.body["wallet"]["realizedPnl"].is_null() && r.body["wallet"]["roiBps"].is_null());
    assert_eq!(r.body["wallet"]["profitSharesPaid"], "32000000");
    assert_eq!(
        h.available(&Owner::Member(c.id)).await,
        (1_000 + 1_288) * USDT
    );
    assert_eq!(h.funds(w).await, 0);
    // a profit at close: settled under `close-<walletId>` before the refund (CPY-33)
    h.pnl(w_late, 20 * USDT).await; // 1 100, mark 1 080
    let r = h
        .call(
            "POST",
            &format!("/v1/copy/follows/{}/unfollow", lead.portfolio),
            &late.token,
            Some(json!({"closePositions": false})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let period: String = sqlx::query_scalar(
        "SELECT period FROM copy_profit_shares WHERE wallet_id = $1 AND period NOT LIKE '20%'",
    )
    .bind(w_late)
    .fetch_one(h.pool())
    .await
    .unwrap();
    assert_eq!(period, format!("close-{w_late}"));
    assert_eq!(
        h.available(&Owner::Member(late.id)).await,
        (1_000 + 1_096) * USDT
    );
    assert_eq!(lead_paid().await, (52 + 4) * USDT);
    h.assert_ledger_balanced().await;
}

/// CPY-14, CPY-18, CPY-33: an unfollow that keeps a position detaches the wallet and takes the
/// last share (`detach-<walletId>`); what it makes after is the copier's own: its close, once flat,
/// takes no share and returns everything.
#[tokio::test]
async fn detach_takes_the_last_share() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    let c = h.member(1_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    h.pnl(w, 100 * USDT).await;
    // an open position of the wallet's futures account
    sqlx::query(
        "INSERT INTO futures_positions (member_id, symbol, size_lots, entry_value, margin, leverage) \
         VALUES ($1, $2, 10, 500000000, 50000000, 10)",
    )
    .bind(w)
    .bind(&h.symbol)
    .execute(h.pool())
    .await
    .unwrap();
    let r = h
        .call(
            "POST",
            &format!("/v1/copy/follows/{}/unfollow", lead.portfolio),
            &c.token,
            Some(json!({"closePositions": false})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["wallet"]["status"], "detached");
    assert_eq!(h.available(&Owner::Member(lead.member.id)).await, 10 * USDT);
    // detached is not mirrored, and the daily job leaves it alone
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    assert!(h.fan_out(lead.portfolio).await.is_empty());
    h.pnl(w, 50 * USDT).await;
    h.clock.set(Utc::now() + Duration::days(1));
    h.cases.run_settle_profit_shares().await.unwrap();
    assert_eq!(h.available(&Owner::Member(lead.member.id)).await, 10 * USDT);
    // the position closes: housekeeping closes the wallet with no share
    sqlx::query("DELETE FROM futures_positions WHERE member_id = $1")
        .bind(w)
        .execute(h.pool())
        .await
        .unwrap();
    h.engine.housekeep().await.unwrap();
    assert_eq!(h.wallet_status(w).await.0, "closed");
    assert_eq!(h.available(&Owner::Member(lead.member.id)).await, 10 * USDT);
    assert_eq!(h.available(&Owner::Member(c.id)).await, 1_140 * USDT);
    h.assert_ledger_balanced().await;
}

/// CPY-18, CPY-33 (OXB-15.7): a detached wallet unfollowed again with `closePositions` stays
/// `detached`: the daily job pays nothing on what it made after the detach and its close takes no
/// share.
#[tokio::test]
async fn a_detached_wallet_unfollowed_again_pays_no_share() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    let c = h.member(1_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    h.pnl(w, 100 * USDT).await;
    sqlx::query(
        "INSERT INTO futures_positions (member_id, symbol, size_lots, entry_value, margin, leverage) \
         VALUES ($1, $2, 10, 500000000, 50000000, 10)",
    )
    .bind(w)
    .bind(&h.symbol)
    .execute(h.pool())
    .await
    .unwrap();
    let path = format!("/v1/copy/follows/{}/unfollow", lead.portfolio);
    let unfollow = |close: bool| {
        h.call(
            "POST",
            &path,
            &c.token,
            Some(json!({"closePositions": close})),
        )
    };
    let r = unfollow(false).await;
    assert_eq!(r.body["wallet"]["status"], "detached", "{:?}", r.body);
    assert_eq!(h.available(&Owner::Member(lead.member.id)).await, 10 * USDT);
    h.pnl(w, 50 * USDT).await;
    // the position does not close at once: the wallet waits, still detached
    let r = unfollow(true).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["wallet"]["status"], "detached", "{:?}", r.body);
    h.clock.set(Utc::now() + Duration::days(1));
    h.cases.run_settle_profit_shares().await.unwrap();
    assert_eq!(
        h.available(&Owner::Member(lead.member.id)).await,
        10 * USDT,
        "no daily share after the detach"
    );
    sqlx::query("DELETE FROM futures_positions WHERE member_id = $1")
        .bind(w)
        .execute(h.pool())
        .await
        .unwrap();
    h.engine.housekeep().await.unwrap();
    assert_eq!(h.wallet_status(w).await.0, "closed");
    assert_eq!(
        h.available(&Owner::Member(lead.member.id)).await,
        10 * USDT,
        "no close share"
    );
    assert_eq!(h.available(&Owner::Member(c.id)).await, 1_140 * USDT);
    h.assert_ledger_balanced().await;
}

/// CPY-26, CPY-50 (OXB-15.7): a suspended portfolio's opening fills are not copied; its
/// reducing fills still are, up to the lead's close (a fill crossing zero is copied as its
/// closing part); restored, it is copied again. The wallet stays `active`.
#[tokio::test]
async fn a_suspended_portfolio_mirrors_only_its_reductions() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let c = h.member(2_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    assert_eq!(h.mirror(lead.portfolio).await, vec![w]);
    assert_eq!(h.venue.position(w, &h.symbol), dec("0.1"));
    let status = |s: &'static str| {
        sqlx::query("UPDATE copy_lead_portfolios SET status = $2 WHERE id = $1")
            .bind(lead.portfolio)
            .bind(s)
            .execute(h.pool())
    };
    status("suspended").await.unwrap();

    // an opening fill: no copy
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    assert!(h.fan_out(lead.portfolio).await.is_empty(), "no new copy");
    assert_eq!(h.copies(w).await.len(), 1);
    // the lead goes from 2 long to 1 short: the copy closes and opens nothing
    h.lead_fill(lead.portfolio, "sell", "3", "50000").await;
    assert_eq!(h.mirror(lead.portfolio).await, vec![w]);
    let copies = h.copies(w).await;
    assert_eq!(copies[1].status, "placed", "{copies:?}");
    assert_eq!(
        copies[1].reduce_quantity.as_deref().map(dec),
        Some(dec("0.1"))
    );
    assert_eq!(copies[1].open_quantity, None);
    assert_eq!(h.venue.position(w, &h.symbol), Decimal::ZERO);
    assert!(h.venue.orders_of(w).iter().skip(1).all(|o| o.reduce_only));
    assert_eq!(h.wallet_status(w).await.0, "active");

    // restored: the next opening fill is copied
    status("active").await.unwrap();
    h.lead_fill(lead.portfolio, "sell", "1", "50000").await;
    assert_eq!(h.mirror(lead.portfolio).await, vec![w]);
    assert!(h.venue.position(w, &h.symbol) < Decimal::ZERO);
    h.assert_ledger_balanced().await;
}

/// CPY-27, CPY-28, CPY-33 (OXB-15.7): while a copy is in flight (its margin moved, its outcome not
/// written), neither the daily settlement nor an unfollow sweeps that margin back: the settlement
/// of the wallet waits for the retry and the unfollow leaves the wallet `unfollowing`.
#[tokio::test]
async fn no_sweep_takes_the_margin_of_a_copy_in_flight() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let c = h.member(2_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    h.pnl(w, 100 * USDT).await;
    h.venue.behave(w, Behaviour::AcceptThenHang);
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    assert_eq!(h.fan_out(lead.portfolio).await, vec![w]);
    cancel_once_accepted(&h, w, 1).await;
    assert_eq!(h.copies(w).await[0].status, "pending");
    let margin = h.available(&Owner::Member(w)).await;
    assert!(margin > 0, "the copy's margin is in the futures account");

    h.clock.set(Utc::now() + Duration::days(1));
    assert!(
        h.cases.run_settle_profit_shares().await.is_err(),
        "the wallet settles on the retry"
    );
    assert_eq!(h.available(&Owner::Member(w)).await, margin, "not swept");
    assert_eq!(h.available(&Owner::Member(lead.member.id)).await, 0);

    let r = h
        .call(
            "POST",
            &format!("/v1/copy/follows/{}/unfollow", lead.portfolio),
            &c.token,
            Some(json!({"closePositions": false})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["wallet"]["status"], "unfollowing", "{:?}", r.body);
    assert_eq!(h.available(&Owner::Member(w)).await, margin, "not swept");

    // the copy lands; the settlement and the unfollow go on
    h.venue.behave(w, Behaviour::Fill);
    h.work(&[w]).await;
    assert_ne!(h.copies(w).await[0].status, "pending");
    h.cases.run_settle_profit_shares().await.unwrap();
    assert!(h.available(&Owner::Member(lead.member.id)).await > 0);
    h.engine.housekeep().await.unwrap();
    assert_eq!(h.wallet_status(w).await.0, "closed");
    h.assert_ledger_balanced().await;
}

// ---- stats ---------------------------------------------------------------------------------

/// CPY-8: the stats job is idempotent; AUM and the copier count come from the copy book (the
/// active wallets' funds, CPY-4); the equity of the day is recorded once per day.
#[tokio::test]
async fn compute_stats_is_idempotent_with_the_copy_book() {
    let h = harness!();
    let lead = h.lead(1_000).await;
    let a = h.member(1_000).await;
    let b = h.member(1_000).await;
    h.follow_ratio(&a, lead.portfolio, 300).await;
    let wb = h.follow_ratio(&b, lead.portfolio, 200).await;
    h.pnl(wb, 25 * USDT).await;
    h.cases.run_compute_stats().await.unwrap();
    let read = || async {
        sqlx::query_as::<_, (String, i64, i32, i32, i64)>(
            "SELECT period, aum, copiers, trading_days, pnl FROM copy_lead_stats WHERE portfolio_id = $1 ORDER BY period",
        )
        .bind(lead.portfolio)
        .fetch_all(h.pool())
        .await
        .unwrap()
    };
    let first = read().await;
    assert_eq!(first.len(), 4, "one row per period");
    for (_, aum, copiers, _, _) in &first {
        assert_eq!((*aum, *copiers), (525 * USDT, 2));
    }
    h.cases.run_compute_stats().await.unwrap();
    assert_eq!(read().await, first, "a second run rewrites the same rows");
    let days: i64 =
        sqlx::query_scalar("SELECT count(*) FROM copy_lead_equity_daily WHERE portfolio_id = $1")
            .bind(lead.portfolio)
            .fetch_one(h.pool())
            .await
            .unwrap();
    assert_eq!(days, 1);
    h.assert_ledger_balanced().await;
}

/// CPY-4, CPY-8, CPY-73: the public stats come from the lead portfolio's own futures account (its
/// fills and its equity), never the lead's personal account.
#[tokio::test]
async fn stats_come_from_the_portfolio_account() {
    let h = harness!();
    let lead = h.lead(1_000).await;
    // the portfolio account: 8 trading days of closing fills, each +10 USDT net of a 1 USDT fee
    for d in 0..8 {
        let seq = h.next_seq();
        h.trade(
            lead.portfolio,
            Uuid::new_v4(),
            &h.symbol,
            "sell",
            "0.01",
            "50000",
            11 * USDT,
            USDT,
            Utc::now() - Duration::days(d),
            seq,
        )
        .await;
    }
    // the lead's personal account: a big loss and 500 USDT that are not the portfolio's
    h.deposit(Owner::Member(lead.member.id), 500 * USDT).await;
    let seq = h.next_seq();
    h.trade(
        lead.member.id,
        Uuid::new_v4(),
        &h.symbol,
        "sell",
        "0.01",
        "50000",
        -400 * USDT,
        0,
        Utc::now(),
        seq,
    )
    .await;
    h.cases.run_compute_stats().await.unwrap();
    let (pnl, days, win, equity): (i64, i32, i32, i64) = sqlx::query_as(
        "SELECT s.pnl, s.trading_days, s.win_rate_bps, e.equity FROM copy_lead_stats s \
         JOIN copy_lead_equity_daily e ON e.portfolio_id = s.portfolio_id \
         WHERE s.portfolio_id = $1 AND s.period = 'all'",
    )
    .bind(lead.portfolio)
    .fetch_one(h.pool())
    .await
    .unwrap();
    assert_eq!((pnl, days, win), (80 * USDT, 8, 10_000));
    assert_eq!(equity, 1_000 * USDT);
}

/// ENG-599: the process stops by aborting the engine's background tasks and then closing the
/// database pool, which waits for every connection in use. The batch tasks of the dispatcher
/// belong to the dispatcher (a `JoinSet`), so aborting it cancels the batches in flight: none is
/// left holding a connection, and the shutdown does not wait on a slow futures engine.
#[tokio::test]
async fn shutdown_with_batches_in_flight_cancels_them() {
    use std::sync::atomic::Ordering;
    use std::time::{Duration as Wait, Instant};

    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let a = h.member(2_000).await;
    h.follow_ratio(&a, lead.portfolio, 1_000).await;
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    // a futures engine that answers an order in a minute: the batch stays in flight
    *h.venue.place_delay.lock().unwrap() = Wait::from_secs(60);

    let tasks: Vec<_> = h.engine.tasks().into_iter().map(tokio::spawn).collect();
    let began = Instant::now();
    while h.venue.placing.load(Ordering::SeqCst) == 0 {
        assert!(
            began.elapsed() < Wait::from_secs(20),
            "a batch never reached the futures engine"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }

    // the process stops: the background tasks are aborted, as `run` does
    let stopped = Instant::now();
    for t in &tasks {
        t.abort();
    }
    for t in tasks {
        assert!(t.await.unwrap_err().is_cancelled());
    }
    while h.venue.placing.load(Ordering::SeqCst) != 0 {
        assert!(
            stopped.elapsed() < Wait::from_secs(5),
            "a batch task outlived its dispatcher"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    // and no connection stays checked out for the pool close to wait on
    loop {
        let pool = h.pool();
        let in_use = pool.size() as usize - pool.num_idle();
        if in_use == 0 {
            break;
        }
        assert!(
            stopped.elapsed() < Wait::from_secs(5),
            "{in_use} connections still in use after the shutdown"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    assert!(stopped.elapsed() < Wait::from_secs(5));
}

// ---- OXB-15.6: ADL fills, close retries, max-loss pages, leverage --------------------------

/// An ADL row of `futures_trades` (RSK-52): no shard, seq or event index, no orders, keyed once by
/// `adl_key`; the reduced position (`maker`) is the maker side, the bankrupt one the taker on
/// `taker_side`.
async fn adl_trade(
    h: &H,
    maker: Uuid,
    taker: Uuid,
    taker_side: &str,
    qty: &str,
    price: &str,
) -> String {
    let key = format!("{}:{maker}:both", Uuid::new_v4());
    sqlx::query(
        "INSERT INTO futures_trades (shard, seq, event_index, symbol, maker_order_id, \
         taker_order_id, maker_member_id, taker_member_id, taker_side, price, quantity, \
         quote_quantity, maker_fee, taker_fee, maker_realized_pnl, taker_realized_pnl, adl_key) \
         VALUES (NULL, NULL, NULL, $1, 0, 0, $2, $3, $4, $5::numeric, $6::numeric, \
         $5::numeric * $6::numeric, 0, 0, 0, 0, $7)",
    )
    .bind(&h.symbol)
    .bind(maker)
    .bind(taker)
    .bind(taker_side)
    .bind(price)
    .bind(qty)
    .bind(&key)
    .execute(h.pool())
    .await
    .unwrap();
    key
}

/// CPY-26, CPY-27, RSK-52: an ADL reduction of the lead (null shard and seq) is applied once to
/// the lead position as a reducing fill keyed `adl:<adlKey>`, and the fan-out keeps following the
/// lead's later stream fills: its close is copied.
#[tokio::test]
async fn an_adl_reduction_is_mirrored_and_the_stream_goes_on() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let c = h.member(1_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    h.mirror(lead.portfolio).await;
    assert_eq!(h.venue.position(w, &h.symbol), dec("0.1"));

    // the lead's long is auto-deleveraged by half: the lead sells as the maker
    let adl = adl_trade(&h, lead.portfolio, Uuid::new_v4(), "buy", "0.5", "49000").await;
    assert_eq!(
        h.mirror(lead.portfolio).await,
        vec![w],
        "the fan-out reads the ADL row"
    );
    let copies = h.copies(w).await;
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[1].lead_fill_key, format!("adl:{adl}"));
    assert_eq!(copies[1].status, "placed");
    let o = h.venue.orders_of(w).pop().unwrap();
    assert!(o.reduce_only);
    assert_eq!((o.side, o.quantity), (Side::Sell, dec("0.05")));
    assert_eq!(o.key, format!("copy:adl:{adl}:r"));
    assert!(h.fan_out(lead.portfolio).await.is_empty(), "applied once");

    // the lead's close after the ADL is copied: the copy closes whole
    h.lead_fill(lead.portfolio, "sell", "0.5", "50000").await;
    assert_eq!(h.mirror(lead.portfolio).await, vec![w]);
    assert_eq!(h.venue.position(w, &h.symbol), dec("0"));
    let lead_position: String = sqlx::query_scalar(
        "SELECT quantity::text FROM copy_lead_positions WHERE portfolio_id = $1 AND symbol = $2",
    )
    .bind(lead.portfolio)
    .bind(&h.symbol)
    .fetch_one(h.pool())
    .await
    .unwrap();
    assert_eq!(dec(&lead_position), dec("0"));
    h.assert_ledger_balanced().await;
}

/// A `futures_orders` row of `member` keyed `key` with `status` (a close the engine sent).
async fn close_order(h: &H, member: Uuid, key: &str, status: &str) {
    sqlx::query(
        "INSERT INTO futures_orders (id, member_id, symbol, side, type, quantity, reduce_only, \
         leverage, margin_price_ticks, idempotency_key, status, hold_amount, shard) \
         VALUES ($6, $1, $2, 'sell', 'market', 0.1, true, 10, 0, $3, $4, 0, $5)",
    )
    .bind(member)
    .bind(&h.symbol)
    .bind(key)
    .bind(status)
    .bind(h.shard)
    // far from the ids the order path takes
    .bind(
        8_000_000_000_000_000_000_i64
            + i64::try_from(Uuid::new_v4().as_u128() % 1_000_000_000_000).unwrap(),
    )
    .execute(h.pool())
    .await
    .unwrap();
}

/// The `copy-close` keys of a wallet's futures orders, sorted.
async fn close_keys(h: &H, wallet: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT idempotency_key FROM futures_orders WHERE member_id = $1 \
         AND idempotency_key LIKE 'copy-close:%' ORDER BY idempotency_key",
    )
    .bind(wallet)
    .fetch_all(h.pool())
    .await
    .unwrap()
}

/// CPY-13, CPY-28: a `stopped` wallet whose close ended (cancelled on a thin book) with its
/// position left gets its close sent again by the housekeeping, under the next attempt's key;
/// while a close is live nothing more is sent.
#[tokio::test]
async fn a_stopped_wallet_holding_a_position_gets_its_close_again() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    let c = h.member(1_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    sqlx::query(
        "UPDATE copy_wallets SET status = 'stopped', stop_reason = 'max_loss' WHERE id = $1",
    )
    .bind(w)
    .execute(h.pool())
    .await
    .unwrap();
    // a long of 0.1 (100 lots) whose first close was cancelled
    sqlx::query(
        "INSERT INTO futures_positions (member_id, symbol, size_lots, entry_value, margin, leverage) \
         VALUES ($1, $2, 100, 5000000000, 500000000, 10)",
    )
    .bind(w)
    .bind(&h.symbol)
    .execute(h.pool())
    .await
    .unwrap();
    // free funds on the wallet's futures account for the close's fee
    h.deposit(Owner::Member(w), 100 * USDT).await;
    // a last price, so a market close passes admission (RSK-8)
    sqlx::query("UPDATE futures_markets SET last_price = 50000 WHERE symbol = $1")
        .bind(&h.symbol)
        .execute(h.pool())
        .await
        .unwrap();
    let first = format!("copy-close:{w}:{}:100:0", h.symbol);
    close_order(&h, w, &first, "canceled").await;
    // while the attempt 1 is live, the housekeeping leaves it to work
    let live = format!("copy-close:{w}:{}:100:1", h.symbol);
    close_order(&h, w, &live, "new").await;
    h.engine.housekeep().await.unwrap();
    assert_eq!(close_keys(&h, w).await, vec![first.clone(), live.clone()]);
    // it ended: the next pass sends the close again, attempt 2
    sqlx::query("UPDATE futures_orders SET status = 'expired' WHERE idempotency_key = $1")
        .bind(&live)
        .execute(h.pool())
        .await
        .unwrap();
    h.engine.housekeep().await.unwrap();
    let again = format!("copy-close:{w}:{}:100:2", h.symbol);
    assert_eq!(close_keys(&h, w).await, vec![first, live, again]);
}

/// CPY-28: the max-loss pass reads the wallets in pages by id, each page after the last one,
/// whatever it changes (`updated_at` is not the order).
#[tokio::test]
async fn the_wallet_pages_go_on_by_id() {
    use oxb_mod_copytrading::infra::mirrors::wallets_in;
    let h = harness!();
    let lead = h.lead(10_000).await;
    let mut ids = Vec::new();
    for _ in 0..3 {
        let c = h.member(100).await;
        let w = h
            .follow(&c, lead.portfolio,
                json!({"amount": (100 * USDT).to_string(), "mode": "fixed_ratio", "maxLossBps": 2_000}))
            .await;
        ids.push(uuid_of(&w["id"]));
    }
    ids.sort();
    let db = &h.app.rt.deps.db;
    // only this test's wallets: start just before the first of them
    let before = Uuid::from_u128(ids[0].as_u128() - 1);
    let page = wallets_in(db.conn(), "active", true, Some(before), 2)
        .await
        .unwrap();
    let got: Vec<Uuid> = page.iter().map(|s| s.id).collect();
    assert_eq!(got, ids[..2].to_vec());
    // touching the wallets does not send the pass back to them
    sqlx::query("UPDATE copy_wallets SET updated_at = now() - interval '1 day' WHERE id = ANY($1)")
        .bind(&ids)
        .execute(h.pool())
        .await
        .unwrap();
    let page = wallets_in(db.conn(), "active", true, Some(ids[1]), 2)
        .await
        .unwrap();
    assert_eq!(page.first().map(|s| s.id), Some(ids[2]));
}

/// CPY-12: a copy opening from flat whose leverage change is refused places no opening order
/// and is recorded `failed` with the error.
#[tokio::test]
async fn a_refused_leverage_change_skips_the_opening_order() {
    let h = harness!();
    let lead = h.lead(10_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 10);
    let c = h.member(1_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 1_000).await;
    h.venue.refuse_leverage.lock().unwrap().insert(w);
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    h.mirror(lead.portfolio).await;
    assert!(
        h.venue.orders_of(w).is_empty(),
        "no order at the old leverage"
    );
    let copy = h.copies(w).await.pop().unwrap();
    assert_eq!(copy.status, "failed");
    assert!(copy.error.unwrap().contains("LEVERAGE_TOO_HIGH"));
    h.assert_ledger_balanced().await;
}

/// CPY-12, RSK-50: the leverage of a copy is the max of the bracket its position's notional
/// falls in, not the symbol's highest.
#[tokio::test]
async fn the_copy_leverage_is_the_bracket_of_its_notional() {
    let h = harness!();
    sqlx::query("DELETE FROM futures_market_brackets WHERE symbol = $1")
        .bind(&h.symbol)
        .execute(h.pool())
        .await
        .unwrap();
    // up to 1 000 USDT at 50×, above at 5×
    sqlx::query(
        "INSERT INTO futures_market_brackets (symbol, bracket, notional_cap, max_leverage, mmr_bps) \
         VALUES ($1, 1, 1000000000, 50, 50), ($1, 2, NULL, 5, 1000)",
    )
    .bind(&h.symbol)
    .execute(h.pool())
    .await
    .unwrap();
    let lead = h.lead(15_000).await;
    h.venue
        .lead_leverage
        .lock()
        .unwrap()
        .insert(lead.portfolio, 50);
    let c = h.member(3_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 3_000).await;
    // 1 × 3 000 / 15 000 = 0.2 at 50 250: about 10 000 USDT, in the 5× bracket
    h.lead_fill(lead.portfolio, "buy", "1", "50000").await;
    h.mirror(lead.portfolio).await;
    assert!(
        h.venue
            .leverages
            .lock()
            .unwrap()
            .contains(&(w, h.symbol.clone(), 5)),
        "{:?}",
        h.venue.leverages.lock().unwrap()
    );
    let o = &h.venue.orders_of(w)[0];
    assert_eq!(o.quantity, dec("0.2"));
    // the margin at 5×: 0.2 × 50 250 / 5 + 5 bps fee
    assert_eq!(
        h.available(&Owner::Member(w)).await,
        2_010_000_000 + 5_025_000
    );
    h.assert_ledger_balanced().await;
}
