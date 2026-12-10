//! Withdrawal gas and the staff actions on a stuck withdrawal on a scripted node (OXB-15.9;
//! WAL-21, WAL-22, WAL-25, XAD-30): a confirmed withdrawal posts the gas it burnt
//! (`withdrawal:<id>:gas`, `fees` → `hot_wallet:ETH`); `adminReplaceWithdrawal` re-signs a stuck
//! one at the same nonce with a higher fee, and when the replaced transaction is the one mined it
//! is still confirmed with its gas; `adminFailWithdrawal` refuses while the stored transaction can
//! still be mined and releases the hold once its nonce is used by another transaction.
//!
//! It needs `TEST_DATABASE_URL` and runs on a database of its own; it is skipped without it. The
//! node is a scripted [`ChainWriter`]; the rest is the app's `Deps` (mock signer, ledger,
//! registry).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use oxb_app::adapters::{WalletAssets, WalletLedger, WalletLedgerTrades};
use oxb_kernel_core::AppError;
use oxb_kernel_http::{Guards, MemberPrincipal, StepUpChecker, ValidateFuture};
use oxb_kernel_testkit::{Arg, exec, fetch_i64, fetch_string};
use oxb_mod_wallet::app::{
    ChainReader, ChainWriter, Components, CreateWithdrawalInput, Meta, ReconSettings, SendOutcome,
    TxReceipt, UseCases, WatchSettings,
};
use oxb_mod_wallet::domain::{ChainBlock, ChainTransfer};
use oxb_mod_wallet::infra::PgStore;
use oxb_mod_wallet::ledger_port::Amount;
use oxb_mod_wallet::{DepositCredit, Funds, Members, Providers};
use uuid::Uuid;

const CHAIN_ID: u64 = 11_155_111;
const ETH_ASSET: &str = "0192a000-0000-7000-8000-000000000001";
const ADDRESS: &str = "0x00000000000000000000000000000000000000c3";
const ETH: i128 = 1_000_000_000_000_000_000;
const GWEI: u128 = 1_000_000_000;

/// The node as the signing path sees it: receipts by hash and how it takes raw bytes.
#[derive(Default)]
struct Node {
    head: u64,
    base_fee: u128,
    receipts: HashMap<String, TxReceipt>,
    /// The node refuses every raw transaction with "nonce too low".
    nonce_used: bool,
}

#[derive(Default)]
struct FakeNode(Mutex<Node>);

#[async_trait]
impl ChainWriter for FakeNode {
    async fn chain_id(&self) -> Result<Option<u64>, AppError> {
        Ok(Some(CHAIN_ID))
    }
    async fn head(&self) -> Result<u64, AppError> {
        Ok(self.0.lock().unwrap().head)
    }
    async fn pending_nonce(&self, _address: &str) -> Result<u64, AppError> {
        Ok(0)
    }
    async fn fees(&self) -> Result<(u128, u128), AppError> {
        Ok((self.0.lock().unwrap().base_fee, GWEI))
    }
    async fn estimate_gas(
        &self,
        _from: &str,
        _to: &str,
        _value: u128,
        _data: &[u8],
    ) -> Result<Option<u64>, AppError> {
        Ok(Some(21_000))
    }
    async fn send_raw(&self, _raw: &str) -> Result<SendOutcome, AppError> {
        Ok(if self.0.lock().unwrap().nonce_used {
            SendOutcome::NonceTooLow("nonce too low".into())
        } else {
            SendOutcome::Sent
        })
    }
    async fn receipt(&self, tx_hash: &str) -> Result<Option<TxReceipt>, AppError> {
        Ok(self.0.lock().unwrap().receipts.get(tx_hash).copied())
    }
    async fn native_balance(&self, _address: &str) -> Result<u128, AppError> {
        Ok(0)
    }
    async fn token_balance(&self, _contract: &str, _holder: &str) -> Result<u128, AppError> {
        Ok(0)
    }
}

/// No chain to watch: the test drives the signing path only.
struct NoChain;

#[async_trait]
impl ChainReader for NoChain {
    async fn chain_id(&self) -> Result<Option<u64>, AppError> {
        Ok(None)
    }
    async fn head(&self) -> Result<u64, AppError> {
        Ok(0)
    }
    async fn block(
        &self,
        _number: u64,
        _transfers: bool,
    ) -> Result<Option<(ChainBlock, Vec<ChainTransfer>)>, AppError> {
        Ok(None)
    }
    async fn token_transfers(
        &self,
        _token: &str,
        _from: u64,
        _to: u64,
    ) -> Result<Vec<ChainTransfer>, AppError> {
        Ok(Vec::new())
    }
    async fn succeeded(&self, _tx_hash: &str) -> Result<bool, AppError> {
        Ok(true)
    }
}

/// Every session stepped up (SEC-9 is not under test here).
struct Fresh;

impl StepUpChecker for Fresh {
    fn require_step_up<'a>(&'a self, _member: &'a MemberPrincipal) -> ValidateFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn stepped_up() -> Arc<Guards> {
    let guards = Guards::new();
    guards.bind_step_up(Arc::new(Fresh)).unwrap();
    Arc::new(guards)
}

/// Members old enough for no `NEW_ACCOUNT` flag (WAL-26).
struct OldMembers;

#[async_trait]
impl Members for OldMembers {
    async fn created_at(&self, _user_id: &str) -> Result<Option<DateTime<Utc>>, AppError> {
        Ok(Some(Utc::now() - TimeDelta::days(30)))
    }
}

fn cases(app: &admin_common::App, node: Arc<FakeNode>) -> UseCases {
    let deps = &app.rt.deps;
    UseCases::new(Components {
        repo: Arc::new(PgStore),
        deposits: Arc::new(PgStore),
        deposit_keys: None,
        watch_store: Arc::new(PgStore),
        chain: Arc::new(NoChain),
        watch: WatchSettings {
            batch_blocks: 100,
            start_block: None,
        },
        writer: node,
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
        guards: stepped_up(),
        providers: Providers {
            assets: Arc::new(WalletAssets::new(deps)),
            funds: Arc::new(WalletLedger::new(deps)),
            members: Arc::new(OldMembers),
            trades: Arc::new(WalletLedgerTrades::new(deps)),
            faucet: Arc::new(oxb_app::adapters::WalletFaucet::new(deps)),
        },
    })
}

/// A member's withdrawal of 0.1 ETH, approved at once (below every threshold, no risk flag).
async fn withdraw(wallet: &UseCases, member: Uuid, key: &str) -> Uuid {
    let w = wallet
        .create_withdrawal(
            &MemberPrincipal {
                user_id: member.to_string(),
                session_id: "session".into(),
                status: "ACTIVE".into(),
            },
            CreateWithdrawalInput {
                asset: "ETH".into(),
                chain_id: i64::try_from(CHAIN_ID).unwrap(),
                amount: (ETH / 10).to_string(),
                address: ADDRESS.into(),
                idempotency_key: key.into(),
            },
        )
        .await
        .unwrap();
    w.id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn withdrawal_gas_is_posted_and_staff_replace_or_fail_a_stuck_withdrawal() {
    let Some(db) = oxb_kernel_testkit::isolated_db().await else {
        eprintln!("skipped: TEST_DATABASE_URL not set");
        return;
    };
    // One confirmation, so a mined withdrawal is final in the pass that sees it.
    exec(
        &db,
        "UPDATE asset_networks SET confirmations = 1 WHERE chain_id = 11155111 AND kind = 'native'",
        &[],
    )
    .await;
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
    let node = Arc::new(FakeNode::default());
    node.0.lock().unwrap().base_fee = 10 * GWEI;
    let wallet = cases(&app, node.clone());

    // The member holds 1 ETH on the real book.
    let member = Uuid::now_v7();
    let ledger = WalletLedger::new(&app.rt.deps);
    let mut tx = app.rt.deps.db.begin().await.unwrap();
    ledger
        .credit_deposit(
            &mut tx,
            &DepositCredit {
                member_id: member,
                asset_id: Uuid::parse_str(ETH_ASSET).unwrap(),
                asset_code: "ETH".into(),
                amount: Amount::from_minor(ETH),
                idempotency_key: "deposit:test".into(),
                reference: "test".into(),
            },
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let text = |sql: &'static str, id: Uuid| {
        let db = &db;
        async move { fetch_string(db, sql, &[Arg::Str(&id.to_string())]).await }
    };
    let gas_posted = |id: Uuid| {
        let db = &db;
        async move {
            fetch_i64(
                db,
                "SELECT count(*) FROM ledger_entries e JOIN ledger_postings p ON p.entry_id = e.id \
                 JOIN ledger_accounts a ON a.id = p.account_id \
                 WHERE e.idempotency_key = $1 AND e.kind = 'fee' \
                 AND a.system_name = 'hot_wallet:ETH' AND p.side = 'credit' \
                 AND p.amount = 42000000000000",
                &[Arg::Str(&format!("withdrawal:{id}:gas"))],
            )
            .await
        }
    };
    let receipt = TxReceipt {
        block_number: 5,
        success: true,
        gas_used: 21_000,
        effective_gas_price: Some(2 * GWEI),
    };

    // 1. A confirmed withdrawal posts the 21 000 × 2 gwei it burnt (WAL-22).
    let first = withdraw(&wallet, member, "w1").await;
    wallet.run_withdrawal_send().await.unwrap();
    let hash = text(
        "SELECT tx_hash FROM wallet_withdrawals WHERE id = $1::uuid",
        first,
    )
    .await;
    {
        let mut n = node.0.lock().unwrap();
        n.receipts.insert(hash.clone(), receipt);
        n.head = 5;
    }
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(
        text(
            "SELECT status::text FROM wallet_withdrawals WHERE id = $1::uuid",
            first
        )
        .await,
        "confirmed"
    );
    assert_eq!(gas_posted(first).await, 1, "the withdrawal's gas is posted");
    assert_eq!(
        text(
            "SELECT gas_fee::text FROM wallet_withdrawals WHERE id = $1::uuid",
            first
        )
        .await,
        "42000000000000"
    );

    // 2. A stuck withdrawal is replaced at the same nonce with a higher fee; the replaced
    //    transaction is the one mined, and it still confirms with its gas (WAL-25).
    let second = withdraw(&wallet, member, "w2").await;
    wallet.run_withdrawal_send().await.unwrap();
    let old_hash = text(
        "SELECT tx_hash FROM wallet_withdrawals WHERE id = $1::uuid",
        second,
    )
    .await;
    let old_cap = text(
        "SELECT max_fee_per_gas::text FROM wallet_withdrawals WHERE id = $1::uuid",
        second,
    )
    .await;
    let admin = app.staff("admin").await.id;
    let replaced = wallet
        .admin_replace_withdrawal(&admin, &second.to_string(), Meta::default())
        .await
        .unwrap();
    let new_hash = replaced.tx_hash.clone().unwrap();
    assert_ne!(new_hash, old_hash, "a new transaction is signed");
    let new_cap = text(
        "SELECT max_fee_per_gas::text FROM wallet_withdrawals WHERE id = $1::uuid",
        second,
    )
    .await;
    let (old_cap, new_cap): (u128, u128) = (old_cap.parse().unwrap(), new_cap.parse().unwrap());
    assert!(
        new_cap >= old_cap + old_cap.div_ceil(8),
        "the fee cap is bumped by 1/8"
    );
    assert_eq!(
        text(
            "SELECT array_to_string(replaced_tx_hashes, ',') FROM wallet_withdrawals WHERE id = $1::uuid",
            second
        )
        .await,
        old_hash
    );
    assert_eq!(
        fetch_i64(
            &db,
            "SELECT count(*) FROM admin_audit_events WHERE action = 'wallet.withdrawal.replace' \
             AND entity_id = $1",
            &[Arg::Str(&second.to_string())],
        )
        .await,
        1,
        "the replacement is audited"
    );
    {
        let mut n = node.0.lock().unwrap();
        n.receipts.insert(old_hash.clone(), receipt);
        n.nonce_used = true;
    }
    wallet.run_withdrawal_send().await.unwrap();
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(
        text(
            "SELECT status::text FROM wallet_withdrawals WHERE id = $1::uuid",
            second
        )
        .await,
        "confirmed"
    );
    assert_eq!(
        text(
            "SELECT tx_hash FROM wallet_withdrawals WHERE id = $1::uuid",
            second
        )
        .await,
        old_hash,
        "the mined transaction's hash is the withdrawal's"
    );
    assert_eq!(
        gas_posted(second).await,
        1,
        "the mined replaced one's gas is posted"
    );

    // 3. Staff fail a stuck withdrawal only once its nonce is used by another transaction.
    node.0.lock().unwrap().nonce_used = false;
    let third = withdraw(&wallet, member, "w3").await;
    wallet.run_withdrawal_send().await.unwrap();
    let refused = wallet
        .admin_fail_withdrawal(&admin, &third.to_string(), "stuck", Meta::default())
        .await
        .unwrap_err();
    assert_eq!(
        refused.code(),
        "WITHDRAWAL_NOT_PENDING",
        "it may still be mined"
    );
    node.0.lock().unwrap().nonce_used = true;
    let failed = wallet
        .admin_fail_withdrawal(&admin, &third.to_string(), "nonce used", Meta::default())
        .await
        .unwrap();
    assert_eq!(failed.failure_reason.as_deref(), Some("nonce used"));
    assert_eq!(
        fetch_i64(
            &db,
            "SELECT count(*) FROM ledger_holds WHERE id = $1::uuid AND status = 'released'",
            &[Arg::Str(&failed.hold_id.to_string())],
        )
        .await,
        1,
        "the hold is released"
    );
    assert_eq!(gas_posted(third).await, 0, "nothing mined, no gas");

    drop(app);
    db.drop_database().await;
}
