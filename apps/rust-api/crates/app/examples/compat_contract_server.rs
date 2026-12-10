//! Dev-only server of the compat contract suite (XAP-32, `packages/compat-contract`): the whole
//! `single` deploy (API, matching, ledger-writer, projectors) on the memory drivers and the
//! Postgres of `TEST_DATABASE_URL` (a fresh database per run, migrated here and dropped when stdin closes), with the development spot markets, two members
//! funded with USDT, BTC and ETH on the spot wallet (a ledger adjustment), each with a
//! `READ`+`TRADE` API key and a `READ` one.
//!
//! `cargo run -p oxb_app --example compat_contract_server -- <port>` prints one JSON line
//! `{ baseUrl, accounts: [{ memberId, apiKey, secret, readApiKey, readSecret }] }` once `/api/v3/ping` answers, and runs until its stdin
//! closes. Test data only: a fresh member per run, nothing is cleaned up.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::time::Duration;

use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_mod_ledger::app::Ledger;
use oxb_mod_ledger::port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, WalletType,
};
use uuid::Uuid;

/// (symbol, base, quote, tick, step, min notional): the development markets of the seed (XAD-21).
const MARKETS: [(&str, &str, &str, &str, &str, &str); 2] = [
    ("BTCUSDT", "BTC", "USDT", "0.01", "0.0001", "5"),
    ("ETHUSDT", "ETH", "USDT", "0.01", "0.0001", "5"),
];

/// Funds of the member, in display units.
const FUNDS: [(&str, i64); 3] = [("USDT", 1_000_000), ("BTC", 10), ("ETH", 100)];

fn main() {
    oxb_app::block_on(serve())
        .expect("runtime")
        .expect("server");
}

async fn serve() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // logs on stderr, `RUST_LOG` or warnings and errors (stdout carries the JSON line)
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .try_init();
    let port: u16 = std::env::args().nth(1).map_or(Ok(17_001), |p| p.parse())?;
    let admin_url = std::env::var("TEST_DATABASE_URL")
        .map_err(|_| "set TEST_DATABASE_URL to a Postgres the suite may use")?;
    // a database of its own per run: the memory event log starts empty, so the projections and
    // cursors of an earlier run must not be there
    let name = format!("oxb_compat_{}", Uuid::now_v7().simple());
    let admin = sqlx::PgPool::connect(&admin_url).await?;
    sqlx::query(&format!("CREATE DATABASE {name}"))
        .execute(&admin)
        .await?;
    let url = with_database(&admin_url, &name)?;
    let port_s = port.to_string();
    let pairs = vec![
        ("DATABASE_URL", url.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
        ("DEPLOY_MODE", "single"),
        ("EVENTLOG_DRIVER", "memory"),
        ("ENGINE_SHARDS", "BTCUSDT=0,ETHUSDT=0"),
        ("PORT", port_s.as_str()),
        // the suite calls faster than the XAP-4 defaults allow
        ("API_RATE_ORDER_LIMIT", "10000"),
        ("API_RATE_OTHER_LIMIT", "10000"),
        ("LOG_LEVEL", "warn"),
    ];
    let cfg = Config::from_vars(&Vars::from_pairs(pairs))?;
    let rt = oxb_app::Runtime::build(cfg.clone()).await?;
    let db = rt.deps.db.clone();
    oxb_kernel_db::migrate_up(&db).await?;

    for (symbol, base, quote, tick, step, notional) in MARKETS {
        sqlx::query(
            "INSERT INTO spot_markets (symbol, base_asset_id, quote_asset_id, base_scale, \
             quote_scale, tick_size, step_size, min_notional) \
             SELECT $1, b.id, q.id, b.scale, q.scale, $4::numeric, $5::numeric, $6::numeric \
             FROM assets b, assets q WHERE b.code = $2 AND q.code = $3 \
             ON CONFLICT (symbol) DO NOTHING",
        )
        .bind(symbol)
        .bind(base)
        .bind(quote)
        .bind(tick)
        .bind(step)
        .bind(notional)
        .execute(db.pool())
        .await?;
    }

    let ledger = Ledger::new(rt.deps.clock.clone());
    let keys = oxb_mod_apikeys::app::UseCases::new(
        db.clone(),
        rt.deps.clock.clone(),
        rt.deps.cipher.clone(),
        rt.deps.cache.clone(),
        rt.deps.ratelimit.clone(),
        rt.deps.guards.clone(),
        std::sync::Arc::new(oxb_app::adapters::ApikeysUsers::new(&rt.deps)),
    );
    let mut accounts = Vec::new();
    for _ in 0..2 {
        let member = oxb_kernel_testkit::seed_user(&db, &oxb_kernel_testkit::email("compat")).await;
        // a key works only for a member holding the current consent (ACC-27)
        oxb_kernel_testkit::seed_consent(&db, &member).await;
        let member = Uuid::parse_str(&member)?;
        fund(&db, &ledger, member).await?;
        let key = |scopes: Vec<ApiKeyScope>| oxb_mod_apikeys::app::CreateApiKeyInput {
            member_id: member,
            label: "compat contract".to_owned(),
            scopes,
            ip_allowlist: Vec::new(),
        };
        let trade = keys
            .create_api_key(key(vec![ApiKeyScope::Read, ApiKeyScope::Trade]))
            .await?;
        let read = keys.create_api_key(key(vec![ApiKeyScope::Read])).await?;
        accounts.push(serde_json::json!({
            "memberId": member.to_string(),
            "apiKey": trade.key.api_key,
            "secret": trade.secret_key,
            "readApiKey": read.key.api_key,
            "readSecret": read.secret_key,
        }));
    }
    drop(rt);

    let server = tokio::spawn(oxb_app::run_single(cfg, false));
    let base = format!("http://127.0.0.1:{port}");
    let mut up = false;
    for _ in 0..600 {
        if ping(port).await {
            up = true;
            break;
        }
        if server.is_finished() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    if !up {
        return Err("the server did not answer /api/v3/ping".into());
    }
    println!(
        "{}",
        serde_json::json!({
            "baseUrl": base,
            "accounts": accounts,
        })
    );
    // until the suite closes our stdin
    tokio::task::spawn_blocking(|| {
        let mut sink = String::new();
        while std::io::stdin().read_line(&mut sink).is_ok_and(|n| n > 0) {
            sink.clear();
        }
    })
    .await?;
    let _ = sqlx::query(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))
        .execute(&admin)
        .await;
    std::process::exit(0);
}

/// `url` with its database name replaced by `name` (the query string kept).
fn with_database(
    url: &str,
    name: &str,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let (head, query) = url
        .split_once('?')
        .map_or((url, None), |(h, q)| (h, Some(q)));
    let cut = head
        .rfind('/')
        .ok_or("TEST_DATABASE_URL has no database name")?;
    let mut out = format!("{}/{name}", &head[..cut]);
    if let Some(q) = query {
        out.push('?');
        out.push_str(q);
    }
    Ok(out)
}

/// Funds `member` with [`FUNDS`] on the spot wallet: one adjustment entry per asset, the
/// `adjustment` system account debited (LED-1).
async fn fund(
    db: &oxb_kernel_db::Db,
    ledger: &Ledger,
    member: Uuid,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut tx = db.begin().await?;
    for (code, units) in FUNDS {
        let (asset_id, scale): (Uuid, i16) =
            sqlx::query_as("SELECT id, scale::int2 FROM assets WHERE code = $1")
                .bind(code)
                .fetch_one(db.pool())
                .await?;
        let minor = i128::from(units) * 10i128.pow(u32::try_from(scale)?);
        let key = |owner| AccountKey {
            owner,
            asset_id,
            book: Book::Real,
            wallet_type: WalletType::Spot,
            sub_balance: SubBalance::Available,
        };
        let credit = ledger.account(&mut tx, &key(Owner::Member(member))).await?;
        let debit = ledger
            .account(&mut tx, &key(Owner::System("adjustment".to_owned())))
            .await?;
        let amount = Amount::from_minor(minor);
        ledger
            .post(
                &mut tx,
                &NewEntry {
                    idempotency_key: format!("compat-contract:{member}:{code}"),
                    kind: EntryKind::Adjustment,
                    reference: Some(format!("compat-contract:{member}")),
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
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn ping(port: u16) -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let Ok(mut s) = tokio::net::TcpStream::connect(("127.0.0.1", port)).await else {
        return false;
    };
    let req = "GET /api/v3/ping HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    if s.write_all(req.as_bytes()).await.is_err() {
        return false;
    }
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf).await;
    buf.starts_with(b"HTTP/1.1 200")
}
