//! The wallet's `UNTRADED_DEPOSIT` flag read from the ledger (WAL-26) and the staff mail of the
//! wallet's alert events (WAL-36), on the real modules. Each test has a database of its own
//! (`isolated_db`, next to `TEST_DATABASE_URL`'s; skipped when it is not set): a relay claims any
//! row of the outbox.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;

use std::sync::Arc;
use std::time::Duration;

use admin_common::App;
use oxb_app::{Runtime, modules};
use oxb_infra_events::PublisherExt;
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::ids;
use oxb_kernel_testkit::{CaptureMailer, IsolatedDb, isolated_db};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewHold, NewPosting, Owner, Side, SubBalance,
    Uuid, WalletType,
};
use serde_json::{Value, json};

const OTP_SECRET: &str = "otp-secret-otp-secret-otp-secret";
const ETH_ASSET: &str = "0192a000-0000-7000-8000-000000000001";
const ETH_NETWORK: &str = "0192a000-0000-7000-8000-000000000101";
const ETH: i128 = 1_000_000_000_000_000_000;
const CHAIN_ID: i64 = 11_155_111;
const USDT_ASSET: &str = "0192a000-0000-7000-8000-000000000002";

fn pairs(url: &str) -> [(&str, &str); 5] {
    [
        ("DATABASE_URL", url),
        ("AUTH_OTP_SECRET", OTP_SECRET),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ]
}

async fn own_db() -> Option<IsolatedDb> {
    let db = isolated_db().await;
    if db.is_none() {
        eprintln!("TEST_DATABASE_URL unset: skipped");
    }
    db
}

// ---- WAL-26 ---------------------------------------------------------------------------------

struct Member {
    id: String,
    token: String,
    email: String,
}

/// The code of an OTP challenge: the cache holds only HMAC(secret, challengeId + code).
async fn code_of(app: &App, challenge_id: &str) -> String {
    let raw = app
        .rt
        .deps
        .cache
        .get(&format!("otp:ch:{challenge_id}"))
        .await
        .unwrap()
        .expect("challenge cached");
    let stored: Value = serde_json::from_slice(&raw).unwrap();
    let hash = stored["hash"].as_str().unwrap().to_owned();
    let challenge_id = challenge_id.to_owned();
    tokio::task::spawn_blocking(move || {
        (0..1_000_000)
            .map(|n| format!("{n:06}"))
            .find(|c| {
                oxb_infra_security::hmac_sha256_hex(
                    OTP_SECRET.as_bytes(),
                    format!("{challenge_id}{c}").as_bytes(),
                ) == hash
            })
            .expect("code found")
    })
    .await
    .unwrap()
}

/// A member signed in by email OTP, with a fresh step-up (SEC-9).
async fn member(app: &App) -> Member {
    let email = oxb_kernel_testkit::email("untraded");
    let r = app
        .call(
            "POST",
            "/v1/auth/email-otp",
            None,
            Some(json!({"email": email})),
        )
        .await;
    assert_eq!(r.status, 200, "requestEmailOtp {:?}", r.body);
    let challenge = r.body["challenge"]["challengeId"].as_str().unwrap();
    let code = code_of(app, challenge).await;
    let device = json!({"deviceId": ids::new_string(), "platform": "IOS", "deviceName": "Test phone", "appVersion": "1.0.0"});
    let r = app
        .call(
            "POST",
            "/v1/auth/email-otp/verify",
            None,
            Some(json!({"challengeId": challenge, "code": code, "device": device, "consent": {"termsVersion": "1", "privacyVersion": "1"}})),
        )
        .await;
    assert_eq!(r.status, 200, "verifyEmailOtp {:?}", r.body);
    let m = Member {
        id: r.body["session"]["user"]["id"].as_str().unwrap().to_owned(),
        token: r.body["session"]["accessToken"]
            .as_str()
            .unwrap()
            .to_owned(),
        email,
    };
    let h = oxb_infra_security::sha256_hex(m.email.as_bytes());
    let (cd, cdat) = (format!("otp:cd:{h}"), format!("otp:cdat:{h}"));
    app.rt
        .deps
        .cache
        .delete(&[cd.as_str(), cdat.as_str()])
        .await
        .unwrap();
    let r = app
        .call(
            "POST",
            "/v1/auth/step-up/otp",
            Some(&m.token),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, 200, "requestStepUpOtp {:?}", r.body);
    let challenge = r.body["challenge"]["challengeId"].as_str().unwrap();
    let code = code_of(app, challenge).await;
    let r = app
        .call(
            "POST",
            "/v1/auth/step-up/verify",
            Some(&m.token),
            Some(json!({"challengeId": challenge, "code": code})),
        )
        .await;
    assert_eq!(r.status, 200, "verifyStepUpOtp {:?}", r.body);
    m
}

fn account(owner: Owner, wallet_type: WalletType, book: Book) -> AccountKey {
    AccountKey {
        owner,
        asset_id: ETH_ASSET.parse().unwrap(),
        book,
        wallet_type,
        sub_balance: SubBalance::Available,
    }
}

/// Posts `amount` from the `debit` account to the `credit` account as one entry of `kind`.
async fn post(
    app: &App,
    ledger: &Ledger,
    kind: EntryKind,
    debit: AccountKey,
    credit: AccountKey,
    amount: i128,
) -> Uuid {
    let mut tx = app.rt.deps.db.begin().await.unwrap();
    let debit = ledger.account(&mut tx, &debit).await.unwrap();
    let credit = ledger.account(&mut tx, &credit).await.unwrap();
    let amount = Amount::from_minor(amount);
    let entry = ledger
        .post(
            &mut tx,
            &NewEntry {
                idempotency_key: ids::new_string(),
                kind,
                reference: None,
                reverses_entry_id: None,
                postings: vec![
                    NewPosting {
                        account_id: debit,
                        side: Side::Debit,
                        amount,
                    },
                    NewPosting {
                        account_id: credit,
                        side: Side::Credit,
                        amount,
                    },
                ],
            },
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    entry.id
}

/// The risk flags of a new withdrawal of 0.1 ETH.
async fn withdrawal_flags(app: &App, m: &Member) -> Vec<String> {
    let r = app
        .call(
            "POST",
            "/v1/wallet/withdrawals",
            Some(&m.token),
            Some(json!({
                "asset": "ETH",
                "chainId": CHAIN_ID,
                "amount": (ETH / 10).to_string(),
                "address": "0x000000000000000000000000000000000000dEaD",
                "idempotencyKey": ids::new_string(),
            })),
        )
        .await;
    assert_eq!(r.status, 201, "createWithdrawal {:?}", r.body);
    let id = r.body["withdrawal"]["id"].as_str().unwrap();
    let flags: Value = sqlx::query_scalar(
        "SELECT to_jsonb(risk_flags) FROM wallet_withdrawals WHERE id = $1::uuid",
    )
    .bind(id)
    .fetch_one(app.pool())
    .await
    .unwrap();
    flags
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_trade_after_the_deposit_clears_the_untraded_flag() {
    let Some(db) = own_db().await else { return };
    let app = admin_common::app_with(&pairs(db.url())).await.unwrap();
    sqlx::query(
        "UPDATE asset_networks SET withdraw_enabled = true, min_withdraw = 1, max_withdraw = NULL \
         WHERE id = $1::uuid",
    )
    .bind(ETH_NETWORK)
    .execute(app.pool())
    .await
    .unwrap();
    let m = member(&app).await;
    let owner = || Owner::Member(m.id.parse().unwrap());
    let hot = || {
        account(
            Owner::System("hot_wallet:ETH".to_owned()),
            WalletType::Funding,
            Book::Real,
        )
    };
    let fees = |w, b| account(Owner::System("fees".to_owned()), w, b);
    let ledger = Ledger::new(app.rt.deps.clock.clone());
    let funding = || account(owner(), WalletType::Funding, Book::Real);
    let spot = || account(owner(), WalletType::Spot, Book::Real);

    // A credited deposit: ETH in the funding wallet, and some in the spot wallet to trade with.
    let entry = post(&app, &ledger, EntryKind::Deposit, hot(), funding(), ETH).await;
    post(&app, &ledger, EntryKind::Deposit, hot(), spot(), ETH).await;
    sqlx::query(
        "INSERT INTO wallet_deposits (id, idempotency_key, user_id, asset_id, chain_id, \
         from_address, to_address, tx_hash, block_number, block_hash, chain_amount, amount, \
         status, ledger_entry_id, seen_at, credited_at, updated_at) \
         VALUES ($1, $2, $3::uuid, $4::uuid, $5, '0xfrom', '0xto', '0xtx', 1, '0xblock', \
         $6::numeric, $6::numeric, 'credited', $7, $8, $8, $8)",
    )
    .bind(ids::new())
    .bind(ids::new_string())
    .bind(&m.id)
    .bind(ETH_ASSET)
    .bind(CHAIN_ID)
    .bind(ETH.to_string())
    .bind(entry)
    .bind(app.rt.deps.clock.now())
    .execute(app.pool())
    .await
    .unwrap();
    let untraded = "UNTRADED_DEPOSIT".to_owned();
    assert!(withdrawal_flags(&app, &m).await.contains(&untraded));

    // An order that never fills: its hold is a `trade` entry, and is no trade.
    let mut tx = app.rt.deps.db.begin().await.unwrap();
    let hold = ledger
        .place_hold(
            &mut tx,
            &NewHold {
                member_id: m.id.parse().unwrap(),
                asset_id: ETH_ASSET.parse().unwrap(),
                book: Book::Real,
                wallet_type: WalletType::Spot,
                amount: Amount::from_minor(ETH / 2),
                idempotency_key: ids::new_string(),
                kind: EntryKind::Trade,
                reference: None,
            },
        )
        .await
        .unwrap();
    ledger
        .release_hold(&mut tx, hold.id, &ids::new_string())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert!(withdrawal_flags(&app, &m).await.contains(&untraded));

    // A paper trade is not a trade of the deposited money.
    let paper = |owner| account(owner, WalletType::Spot, Book::Paper);
    post(
        &app,
        &ledger,
        EntryKind::Trade,
        paper(Owner::System("faucet".to_owned())),
        paper(owner()),
        ETH,
    )
    .await;
    assert!(withdrawal_flags(&app, &m).await.contains(&untraded));

    // A fill.
    post(
        &app,
        &ledger,
        EntryKind::Trade,
        spot(),
        fees(WalletType::Spot, Book::Real),
        ETH / 10,
    )
    .await;
    assert!(!withdrawal_flags(&app, &m).await.contains(&untraded));

    app.pool().close().await;
    db.drop_database().await;
}

/// One binary order of the member on a fresh round of the first seeded symbol, created now.
async fn binary_order(app: &App, member: &str, book: &str, status: &str) {
    let now = app.rt.deps.clock.now();
    let round = ids::new();
    sqlx::query(
        "INSERT INTO binary_rounds (id, symbol_id, opens_at, locks_at, settles_at, status, \
         payout_rate) SELECT $1, s.id, t.o, t.o + interval '1 minute', \
         t.o + interval '2 minutes', 'settled', s.payout_rate FROM binary_symbols s, \
         (SELECT $2 - make_interval(mins => (random() * 1e6)::int) AS o) t \
         ORDER BY s.code LIMIT 1",
    )
    .bind(round)
    .bind(now)
    .execute(app.pool())
    .await
    .unwrap();
    let settled = status != "open";
    sqlx::query(
        "INSERT INTO binary_orders (id, user_id, round_id, symbol_id, book, side, stake, \
         payout_rate, status, payout, idempotency_key, settled_at, created_at) \
         SELECT $1, $2::uuid, r.id, r.symbol_id, $3, 'up', 1000000, r.payout_rate, \
         $4::binary_order_status, CASE WHEN $5 THEN 0 END, $6, CASE WHEN $5 THEN $7 END, $7 \
         FROM binary_rounds r WHERE r.id = $8",
    )
    .bind(ids::new())
    .bind(member)
    .bind(book)
    .bind(status)
    .bind(settled)
    .bind(ids::new_string())
    .bind(now)
    .bind(round)
    .execute(app.pool())
    .await
    .unwrap();
}

#[tokio::test]
async fn a_settled_real_binary_stake_counts_as_a_trade_of_its_asset() {
    use oxb_mod_wallet::Trades as _;
    let Some(db) = own_db().await else { return };
    let app = admin_common::app_with(&pairs(db.url())).await.unwrap();
    let m = member(&app).await;
    let user: Uuid = m.id.parse().unwrap();
    let usdt: Uuid = USDT_ASSET.parse().unwrap();
    let trades = oxb_app::adapters::WalletLedgerTrades::new(&app.rt.deps);
    let since = app.rt.deps.clock.now() - chrono::Duration::seconds(1);
    let traded = || trades.traded_since(user, usdt, since);

    // An open stake, a void refund and settled paper stakes are no trade.
    binary_order(&app, &m.id, "real", "open").await;
    binary_order(&app, &m.id, "real", "void").await;
    binary_order(&app, &m.id, "paper", "won").await;
    binary_order(&app, &m.id, "paper", "lost").await;
    assert!(!traded().await.unwrap());

    // A settled real stake is, for the binary quote asset only.
    binary_order(&app, &m.id, "real", "lost").await;
    assert!(traded().await.unwrap());
    let eth: Uuid = ETH_ASSET.parse().unwrap();
    assert!(!trades.traded_since(user, eth, since).await.unwrap());
    // Placed before the deposit: no trade since.
    let later = app.rt.deps.clock.now() + chrono::Duration::seconds(5);
    assert!(!trades.traded_since(user, usdt, later).await.unwrap());

    app.pool().close().await;
    db.drop_database().await;
}

// ---- WAL-36 ---------------------------------------------------------------------------------

#[tokio::test]
async fn wallet_alert_events_mail_the_wallet_approvers() {
    let Some(db) = own_db().await else { return };
    let rt = Runtime::build(Config::from_vars(&Vars::from_pairs(pairs(db.url()))).unwrap())
        .await
        .unwrap();
    let mailer = Arc::new(CaptureMailer::new());
    let mut deps = rt.deps.clone();
    deps.mailer = mailer.clone();
    deps.mail = Arc::new(oxb_infra_mailer::TemplatedMailer::new(
        oxb_infra_mailer::Renderer::embedded(),
        mailer.clone(),
    ));
    let mods = modules::build(&deps).unwrap();
    let mut registry = oxb_infra_queue::JobRegistry::new();
    for m in &mods {
        m.jobs(&mut registry, &*rt.outbox).unwrap();
    }
    let app = App {
        router: axum::Router::new(),
        rt,
    };
    let admin = app.staff("admin").await;
    let moderator = app.staff("moderator").await;
    let workers = app
        .rt
        .queue
        .start(
            registry,
            oxb_infra_queue::WorkerConfig {
                concurrency: 2,
                shutdown_timeout: Duration::from_secs(2),
            },
        )
        .unwrap();
    let relay =
        oxb_infra_events::Relay::new(Arc::clone(&app.rt.outbox), Duration::from_millis(100))
            .start();

    let (deposit, hot_network, drift_network) =
        (ids::new_string(), ids::new_string(), ids::new_string());
    let network = |id: &str| json!({"networkId": id, "assetId": ETH_ASSET, "chainId": CHAIN_ID});
    let mut tx = app.rt.deps.db.begin().await.unwrap();
    for (topic, payload) in [
        (
            "wallet.depositReorged",
            json!({"depositId": deposit, "userId": ids::new_string()}),
        ),
        ("wallet.hotWalletOverLimit", network(&hot_network)),
        ("wallet.chainDrifted", network(&drift_network)),
    ] {
        app.rt
            .outbox
            .publish_json(&mut tx, topic, &payload)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();

    let ids = [deposit, hot_network, drift_network];
    let mut mails = Vec::new();
    for _ in 0..200 {
        mails = mailer.to(&admin.email);
        if mails.len() >= ids.len() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    for id in &ids {
        assert!(
            mails.iter().any(|m| m.text.contains(id)),
            "no staff mail for {id}: {} mails",
            mails.len()
        );
    }
    assert!(mailer.to(&moderator.email).is_empty());

    relay.shutdown(Duration::from_secs(2)).await;
    workers.shutdown().await;
    drop(mods);
    app.pool().close().await;
    db.drop_database().await;
}

/// WAL-26, ACC-204: `auth.passwordChanged` (a first password, a change or a removal) flags the
/// member's withdrawals `SECURITY_CHANGE` for 24 h, through the wallet's listener.
#[tokio::test]
async fn a_password_change_flags_withdrawals_as_a_security_change() {
    let Some(db) = own_db().await else { return };
    // one build of the modules serves both the routes and the jobs (the guards bind once)
    let rt = Runtime::build(Config::from_vars(&Vars::from_pairs(pairs(db.url()))).unwrap())
        .await
        .unwrap();
    let mods = modules::build(&rt.deps).unwrap();
    let settings = oxb_kernel_http::HttpSettings::from_config(&rt.deps.config);
    let (router, _) = oxb_kernel_http::build_with(
        &settings,
        mods.iter().map(|m| m.router()).collect(),
        mods.iter().filter_map(|m| m.extra_router()).collect(),
        &oxb_kernel_http::Readiness::new(vec![]),
    );
    let mut registry = oxb_infra_queue::JobRegistry::new();
    for m in &mods {
        m.jobs(&mut registry, &*rt.outbox).unwrap();
    }
    let app = App { router, rt };
    let workers = app
        .rt
        .queue
        .start(
            registry,
            oxb_infra_queue::WorkerConfig {
                concurrency: 2,
                shutdown_timeout: Duration::from_secs(2),
            },
        )
        .unwrap();
    let relay =
        oxb_infra_events::Relay::new(Arc::clone(&app.rt.outbox), Duration::from_millis(100))
            .start();
    sqlx::query(
        "UPDATE asset_networks SET withdraw_enabled = true, min_withdraw = 1, max_withdraw = NULL \
         WHERE id = $1::uuid",
    )
    .bind(ETH_NETWORK)
    .execute(app.pool())
    .await
    .unwrap();
    let m = member(&app).await;
    let ledger = Ledger::new(app.rt.deps.clock.clone());
    let hot = account(
        Owner::System("hot_wallet:ETH".to_owned()),
        WalletType::Funding,
        Book::Real,
    );
    let funding = account(
        Owner::Member(m.id.parse().unwrap()),
        WalletType::Funding,
        Book::Real,
    );
    post(&app, &ledger, EntryKind::Deposit, hot, funding, ETH).await;
    let security = "SECURITY_CHANGE".to_owned();
    assert!(!withdrawal_flags(&app, &m).await.contains(&security));

    let mut tx = app.rt.deps.db.begin().await.unwrap();
    app.rt
        .outbox
        .publish_json(
            &mut tx,
            "auth.passwordChanged",
            &json!({"userId": m.id, "change": "CHANGED"}),
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let mut recorded = false;
    for _ in 0..200 {
        let at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar(
            "SELECT password_changed_at FROM wallet_withdraw_settings WHERE user_id = $1::uuid",
        )
        .bind(&m.id)
        .fetch_optional(app.pool())
        .await
        .unwrap()
        .flatten();
        if at.is_some() {
            recorded = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(recorded, "the wallet recorded the password change");
    assert!(withdrawal_flags(&app, &m).await.contains(&security));

    relay.shutdown(Duration::from_secs(2)).await;
    workers.shutdown().await;
    drop(mods);
    app.pool().close().await;
    db.drop_database().await;
}
