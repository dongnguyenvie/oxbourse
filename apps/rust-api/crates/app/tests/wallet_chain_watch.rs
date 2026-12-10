//! The chain watcher on a scripted chain (OXB-15.8; WAL-11, WAL-12, WAL-33): a transfer the
//! exchange sent itself (a gas top-up from the hot wallet, a deposit address sending) is not a
//! deposit, and an ERC-20 deposit credited before a reorg keeps its key when its transaction is
//! mined again at another log index, so it is credited once.
//!
//! It needs `TEST_DATABASE_URL` and runs on a database of its own (the chain cursor of Sepolia is
//! global); it is skipped without it. The node is a scripted [`ChainReader`]; the rest is the
//! app's `Deps` (mock signer, ledger, registry).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use oxb_app::adapters::{
    WalletAdmin, WalletAssets, WalletAuth, WalletLedger, WalletLedgerTrades, WalletUsers,
};
use oxb_infra_signer::KeyRef;
use oxb_kernel_core::AppError;
use oxb_kernel_testkit::{Arg, exec, fetch_i64};
use oxb_mod_wallet::Providers;
use oxb_mod_wallet::app::{ChainReader, Components, ReconSettings, UseCases, WatchSettings};
use oxb_mod_wallet::domain::{ChainBlock, ChainTransfer};
use oxb_mod_wallet::infra::{EvmChain, PgStore};

const CHAIN_ID: u64 = 11_155_111;
const USDT_ASSET: &str = "0192a000-0000-7000-8000-000000000002";
const TOKEN: &str = "0x00000000000000000000000000000000000000aa";
const OUTSIDER: &str = "0x00000000000000000000000000000000000000bb";
const ALICE: &str = "0x00000000000000000000000000000000000000a1";
const BOB: &str = "0x00000000000000000000000000000000000000b2";
const MILLI_ETH: u128 = 1_000_000_000_000_000;

fn hash(tag: u64) -> String {
    format!("0x{tag:064x}")
}

/// One scripted chain: blocks by height with their native transfers, and the token's logs.
#[derive(Default)]
struct Script {
    head: u64,
    blocks: BTreeMap<u64, (ChainBlock, Vec<ChainTransfer>)>,
    logs: Vec<ChainTransfer>,
}

#[derive(Default)]
struct FakeChain(Mutex<Script>);

#[async_trait]
impl ChainReader for FakeChain {
    async fn chain_id(&self) -> Result<Option<u64>, AppError> {
        Ok(Some(CHAIN_ID))
    }

    async fn head(&self) -> Result<u64, AppError> {
        Ok(self.0.lock().unwrap().head)
    }

    async fn block(
        &self,
        number: u64,
        transfers: bool,
    ) -> Result<Option<(ChainBlock, Vec<ChainTransfer>)>, AppError> {
        let s = self.0.lock().unwrap();
        Ok(s.blocks
            .get(&number)
            .map(|(b, t)| (b.clone(), if transfers { t.clone() } else { Vec::new() })))
    }

    async fn token_transfers(
        &self,
        token: &str,
        from: u64,
        to: u64,
    ) -> Result<Vec<ChainTransfer>, AppError> {
        let s = self.0.lock().unwrap();
        Ok(s.logs
            .iter()
            .filter(|l| l.token.as_deref() == Some(token))
            .filter(|l| (from..=to).contains(&l.block_number))
            .cloned()
            .collect())
    }

    async fn succeeded(&self, _tx_hash: &str) -> Result<bool, AppError> {
        Ok(true)
    }
}

/// A chain of `count` blocks from height 1, hashes tagged by `fork` so another fork differs.
fn blocks(fork: u64, count: u64) -> BTreeMap<u64, (ChainBlock, Vec<ChainTransfer>)> {
    (1..=count)
        .map(|n| {
            let parent = if n == 1 {
                hash(0)
            } else {
                hash(fork * 1000 + n - 1)
            };
            let b = ChainBlock {
                number: n,
                hash: hash(fork * 1000 + n),
                parent_hash: parent,
            };
            (n, (b, Vec::new()))
        })
        .collect()
}

fn native(from: &str, to: &str, value: u128, block: &ChainBlock, tx: u64) -> ChainTransfer {
    ChainTransfer {
        token: None,
        from: from.to_owned(),
        to: to.to_owned(),
        value,
        block_number: block.number,
        block_hash: block.hash.clone(),
        tx_hash: hash(tx),
        log_index: None,
        position: None,
    }
}

fn log(
    from: &str,
    to: &str,
    value: u128,
    block: &ChainBlock,
    tx: u64,
    index: u64,
) -> ChainTransfer {
    ChainTransfer {
        token: Some(TOKEN.to_owned()),
        from: from.to_owned(),
        to: to.to_owned(),
        value,
        block_number: block.number,
        block_hash: block.hash.clone(),
        tx_hash: hash(tx),
        log_index: Some(index),
        position: None,
    }
}

fn cases(app: &admin_common::App, chain: Arc<FakeChain>) -> UseCases {
    let deps = &app.rt.deps;
    UseCases::new(Components {
        repo: Arc::new(PgStore),
        deposits: Arc::new(PgStore),
        deposit_keys: None,
        watch_store: Arc::new(PgStore),
        chain,
        watch: WatchSettings {
            batch_blocks: 100,
            start_block: Some(1),
        },
        writer: Arc::new(EvmChain::new(&deps.config.chain)),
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
            step_up: Arc::new(WalletAuth::new(deps)),
            members: Arc::new(WalletUsers::new(deps)),
            trades: Arc::new(WalletLedgerTrades::new(deps)),
            staff: Arc::new(WalletAdmin),
            faucet: Arc::new(oxb_app::adapters::WalletFaucet::new(deps)),
        },
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exchange_sent_transfers_are_not_deposits_and_a_reorged_deposit_is_credited_once() {
    let Some(db) = oxb_kernel_testkit::isolated_db().await else {
        eprintln!("skipped: TEST_DATABASE_URL not set");
        return;
    };
    // The USDT test token on Sepolia: one confirmation, so a deposit is credited in its tick.
    exec(
        &db,
        "INSERT INTO asset_networks (id, asset_id, chain_id, kind, contract_address, decimals, \
           min_deposit, min_withdraw, withdraw_fee, confirmations, deposit_enabled, \
           withdraw_enabled, updated_at) \
         VALUES (gen_random_uuid(), $1::uuid, 11155111, 'erc20', $2, 6, 1, 1, 0, 1, true, false, \
           now())",
        &[Arg::Str(USDT_ASSET), Arg::Str(TOKEN)],
    )
    .await;
    for (i, address) in [("1", ALICE), ("2", BOB)] {
        exec(
            &db,
            "INSERT INTO wallet_deposit_addresses (user_id, derivation_index, address, created_at) \
             VALUES (gen_random_uuid(), $1::bigint, $2, now())",
            &[Arg::Str(i), Arg::Str(address)],
        )
        .await;
    }
    let app = admin_common::app_with(&[
        ("DATABASE_URL", db.url()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
        ("SIGNER", "mock"),
    ])
    .await
    .unwrap();
    let hot = app
        .rt
        .deps
        .signer
        .address(KeyRef::Hot)
        .await
        .unwrap()
        .to_hex();

    // Block 1: a gas top-up from the hot wallet to Alice (WAL-33), a native deposit from outside,
    // Bob's deposit address paying Alice's (only the exchange signs for it), and a USDT deposit
    // from outside at block-wide log index 5.
    let chain = Arc::new(FakeChain::default());
    {
        let mut s = chain.0.lock().unwrap();
        s.blocks = blocks(1, 1);
        let b1 = s.blocks[&1].0.clone();
        s.blocks.get_mut(&1).unwrap().1 = vec![
            native(&hot, ALICE, 5 * MILLI_ETH, &b1, 101),
            native(OUTSIDER, ALICE, 7 * MILLI_ETH, &b1, 102),
            native(BOB, ALICE, 3 * MILLI_ETH, &b1, 103),
        ];
        s.logs = vec![log(OUTSIDER, ALICE, 25_000_000, &b1, 104, 5)];
        s.head = 1;
    }
    let wallet = cases(&app, chain.clone());
    wallet.run_chain_watch().await.unwrap();

    let deposits = |sql: &'static str, arg: String| {
        let db = &db;
        async move { fetch_i64(db, sql, &[Arg::Str(&arg)]).await }
    };
    assert_eq!(
        deposits(
            "SELECT count(*) FROM wallet_deposits WHERE from_address = $1",
            hot.clone()
        )
        .await,
        0,
        "a gas top-up from the hot wallet is not a deposit"
    );
    assert_eq!(
        deposits(
            "SELECT count(*) FROM wallet_deposits WHERE from_address = $1",
            BOB.to_owned()
        )
        .await,
        0,
        "a transfer from a deposit address is not a deposit"
    );
    assert_eq!(
        deposits(
            "SELECT count(*) FROM wallet_deposits WHERE tx_hash = $1 AND status = 'seen'",
            hash(102)
        )
        .await,
        1,
        "a native deposit from outside is recorded"
    );
    assert_eq!(
        deposits(
            "SELECT count(*) FROM wallet_deposits WHERE tx_hash = $1 AND status = 'credited'",
            hash(104)
        )
        .await,
        1,
        "the USDT deposit is credited"
    );

    // A reorg replaces block 1; the USDT transaction is mined again in block 2 at log index 0.
    {
        let mut s = chain.0.lock().unwrap();
        s.blocks = blocks(2, 2);
        let b2 = s.blocks[&2].0.clone();
        s.logs = vec![log(OUTSIDER, ALICE, 25_000_000, &b2, 104, 0)];
        s.head = 2;
    }
    wallet.run_chain_watch().await.unwrap();
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposits(
            "SELECT count(*) FROM wallet_deposits WHERE tx_hash = $1",
            hash(104)
        )
        .await,
        1,
        "the re-mined transaction keeps its deposit key"
    );
    assert_eq!(
        deposits(
            "SELECT count(*) FROM wallet_deposits WHERE tx_hash = $1 AND status = 'credited' \
             AND reorged_at IS NOT NULL",
            hash(104)
        )
        .await,
        1,
        "the credited deposit is flagged once and never credited again"
    );
    let entries = fetch_i64(
        &db,
        "SELECT count(*) FROM ledger_entries WHERE idempotency_key LIKE $1",
        &[Arg::Str(&format!("deposit:{CHAIN_ID}:{}:%", hash(104)))],
    )
    .await;
    assert_eq!(entries, 1, "one ledger deposit entry");

    drop(app);
    db.drop_database().await;
}
