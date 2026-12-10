//! FCT-12 (OXB-15.11): once any faucet grant exists, `createWithdrawal` answers
//! `WITHDRAWALS_DISABLED_DEMO` with `DEMO_FAUCET_ENABLED` off, for every member, whether or not
//! they were granted anything.
//!
//! It needs `TEST_DATABASE_URL` and runs on a database of its own (a grant stops every withdrawal
//! of the database it is in); it is skipped without it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use oxb_app::adapters::{WalletAssets, WalletFaucet, WalletLedger};
use oxb_app::adapters::{WalletLedgerTrades, WalletUsers};
use oxb_kernel_testkit::{Arg, exec};
use oxb_mod_wallet::Providers;
use oxb_mod_wallet::app::{
    Components, CreateWithdrawalInput, ReconSettings, UseCases, WatchSettings,
};
use oxb_mod_wallet::infra::{EvmChain, PgStore};
use std::sync::Arc;
use uuid::Uuid;

const ETH_ASSET: &str = "0192a000-0000-7000-8000-000000000001";

/// The module's use cases with the demo faucet flag off.
fn cases(app: &admin_common::App) -> UseCases {
    let deps = &app.rt.deps;
    let chain = Arc::new(EvmChain::new(&deps.config.chain));
    UseCases::new(Components {
        repo: Arc::new(PgStore),
        deposits: Arc::new(PgStore),
        deposit_keys: None,
        watch_store: Arc::new(PgStore),
        chain: chain.clone(),
        watch: WatchSettings {
            batch_blocks: 100,
            start_block: None,
        },
        writer: chain,
        send_store: Arc::new(PgStore),
        sweep_store: Arc::new(PgStore),
        recon_store: Arc::new(PgStore),
        recon: ReconSettings {
            cold_address: None,
            tolerance: 0,
        },
        demo_faucet: false,
        signer: deps.signer.clone(),
        db: deps.db.clone(),
        clock: deps.clock.clone(),
        events: deps.events.clone(),
        audit: deps.audit.clone(),
        guards: deps.guards.clone(),
        providers: Providers {
            assets: Arc::new(WalletAssets::new(deps)),
            funds: Arc::new(WalletLedger::new(deps)),
            members: Arc::new(WalletUsers::new(deps)),
            trades: Arc::new(WalletLedgerTrades::new(deps)),
            faucet: Arc::new(WalletFaucet::new(deps)),
        },
    })
}

/// The error code of a member's withdrawal request. Without a grant the request gets as far as
/// the step-up check (SEC-9), which the session never passed.
async fn refusal(wallet: &UseCases, member: Uuid) -> String {
    wallet
        .create_withdrawal(
            &oxb_kernel_http::MemberPrincipal {
                user_id: member.to_string(),
                session_id: "session".into(),
                status: "ACTIVE".into(),
            },
            CreateWithdrawalInput {
                asset: "ETH".into(),
                chain_id: 11_155_111,
                amount: "100000000000000000".into(),
                address: "0x00000000000000000000000000000000000000c3".into(),
                idempotency_key: "w1".into(),
            },
        )
        .await
        .unwrap_err()
        .code()
        .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_faucet_grant_stops_every_withdrawal_with_the_flag_off() {
    let Some(db) = oxb_kernel_testkit::isolated_db().await else {
        eprintln!("skipped: TEST_DATABASE_URL not set");
        return;
    };
    let app = admin_common::app_with(&[
        ("DATABASE_URL", db.url()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
        ("SIGNER", "mock"),
    ])
    .await
    .unwrap();
    assert!(!app.rt.deps.config.faucet.enabled);
    let wallet = cases(&app);
    let (granted, other) = (Uuid::now_v7(), Uuid::now_v7());
    assert_eq!(refusal(&wallet, other).await, "STEP_UP_REQUIRED");

    exec(
        &db,
        "INSERT INTO faucet_grants (id, user_id, asset_id, asset_code, amount, source,          idempotency_key, entry_id, created_at)          VALUES ($1::uuid, $2::uuid, $3::uuid, 'ETH', 1, 'MEMBER', 'k', $4::uuid, now())",
        &[
            Arg::Str(&Uuid::now_v7().to_string()),
            Arg::Str(&granted.to_string()),
            Arg::Str(ETH_ASSET),
            Arg::Str(&Uuid::now_v7().to_string()),
        ],
    )
    .await;

    assert_eq!(refusal(&wallet, granted).await, "WITHDRAWALS_DISABLED_DEMO");
    assert_eq!(
        refusal(&wallet, other).await,
        "WITHDRAWALS_DISABLED_DEMO",
        "the whole deploy, not only the granted member"
    );

    drop(app);
    db.drop_database().await;
}
