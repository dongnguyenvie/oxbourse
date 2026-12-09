//! The on-chain wallet end to end on a local Anvil chain (OXB-6.11; WAL-11, WAL-12, WAL-21,
//! WAL-22, WAL-25, WAL-27, WAL-33, WAL-34): deposit detection with confirmations, a reorg that
//! drops a seen deposit and one that flags a credited deposit, a withdrawal with step-up and
//! four-eyes approval signed by the mock signer, broadcast, confirmed with its hold captured, a
//! reverted withdrawal with its hold released, sweeps with an ERC-20 gas top-up and the hot wallet
//! limit alert, and the chain reconciliation drift alert.
//!
//! It needs `TEST_DATABASE_URL` (a Postgres it migrates) and the `anvil` binary (`ANVIL_BIN`, or
//! `anvil` on `PATH` or in `~/.foundry/bin`); it is skipped without either. Anvil runs with chain
//! id 11155111 (the Sepolia guard of WAL-1 and the seeded ETH network apply unchanged) and its
//! default accounts, the public test mnemonic the mock signer derives from: account 0 is the hot
//! wallet. No key is configured or committed. The jobs run in process through `UseCases` on the
//! same `Deps` as the HTTP router; the suite resets the wallet rows of chain 11155111 first, so a
//! fresh chain never meets a cursor or nonce of an earlier run.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use admin_common::{App, Resp};
use oxb_app::adapters::{NoTrades, WalletAdmin, WalletAuth, WalletLedger, WalletUsers};
use oxb_infra_chain::{HttpTransport, RpcTransport};
use oxb_infra_signer::KeyRef;
use oxb_mod_wallet::Providers;
use oxb_mod_wallet::app::{Components, ReconSettings, UseCases, WatchSettings};
use oxb_mod_wallet::domain::DepositKeys;
use oxb_mod_wallet::infra::{EvmChain, PgStore};
use serde_json::{Value, json};

const CHAIN_ID: i64 = 11_155_111;
/// The dev xpub of `.env.example`: the node `m/44'/60'/1'/0` of the public Anvil test mnemonic.
const DEV_XPUB: &str = "xpub6EFHUEbYV13535ChA9yg5xZTWowwFCmFoWnhLbwkd91xHoirGu89GTZwBSUBnBpFeY5EV2cgof8yuyDnkeGALcD8DgGYJSiQfkxKpunWTX1";
const ETH_ASSET: &str = "0192a000-0000-7000-8000-000000000001";
const ETH_NETWORK: &str = "0192a000-0000-7000-8000-000000000101";
const USDT_ASSET: &str = "0192a000-0000-7000-8000-000000000002";
const ETH: u128 = 1_000_000_000_000_000_000;
const OTP_SECRET: &str = "otp-secret-otp-secret-otp-secret";

/// A minimal ERC-20 (MIT): `mint(address,uint256)`, `transfer(address,uint256)`,
/// `balanceOf(address)` and the `Transfer` event, compiled with solc 0.8.24 (optimizer, paris):
///
/// ```solidity
/// contract T {
///     mapping(address => uint256) public balanceOf;
///     event Transfer(address indexed from, address indexed to, uint256 value);
///     function mint(address to, uint256 v) external { balanceOf[to] += v; emit Transfer(address(0), to, v); }
///     function transfer(address to, uint256 v) external returns (bool) {
///         require(balanceOf[msg.sender] >= v);
///         balanceOf[msg.sender] -= v; balanceOf[to] += v; emit Transfer(msg.sender, to, v); return true;
///     }
/// }
/// ```
const TOKEN_CODE: &str = "0x608060405234801561001057600080fd5b506102b0806100206000396000f3fe608060405234801561001057600080fd5b50600436106100415760003560e01c806340c10f191461004657806370a082311461005b578063a9059cbb1461008e575b600080fd5b6100596100543660046101d2565b6100b1565b005b61007b6100693660046101fc565b60006020819052908152604090205481565b6040519081526020015b60405180910390f35b6100a161009c3660046101d2565b610111565b6040519015158152602001610085565b6001600160a01b038216600090815260208190526040812080548392906100d9908490610234565b90915550506040518181526001600160a01b0383169060009060008051602061025b8339815191529060200160405180910390a35050565b3360009081526020819052604081205482111561012d57600080fd5b336000908152602081905260408120805484929061014c908490610247565b90915550506001600160a01b03831660009081526020819052604081208054849290610179908490610234565b90915550506040518281526001600160a01b03841690339060008051602061025b8339815191529060200160405180910390a35060015b92915050565b80356001600160a01b03811681146101cd57600080fd5b919050565b600080604083850312156101e557600080fd5b6101ee836101b6565b946020939093013593505050565b60006020828403121561020e57600080fd5b610217826101b6565b9392505050565b634e487b7160e01b600052601160045260246000fd5b808201808211156101b0576101b061021e565b818103818111156101b0576101b061021e56feddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3efa2646970667358221220c43c0ef95b6173e894b5e025fc2caa79654561b9e3c77ec9a7733612d726697664736f6c63430008180033";
/// A contract whose code always reverts (`PUSH1 0 PUSH1 0 REVERT`): a native transfer to it fails
/// on chain.
const REVERTER_CODE: &str = "0x6005600c60003960056000f360006000fd";

// --- Anvil -----------------------------------------------------------------------------------

struct Anvil {
    child: Child,
    rpc: HttpTransport,
    accounts: Vec<String>,
    url: String,
}

impl Drop for Anvil {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn anvil_bin() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ANVIL_BIN") {
        return Some(PathBuf::from(p));
    }
    let on_path = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join("anvil"))
            .find(|p| p.is_file())
    });
    on_path.or_else(|| {
        let home = std::env::var_os("HOME")?;
        let p = PathBuf::from(home).join(".foundry/bin/anvil");
        p.is_file().then_some(p)
    })
}

fn hex(v: u128) -> String {
    format!("0x{v:x}")
}

fn parse_hex(v: &Value) -> u128 {
    let s = v.as_str().expect("hex quantity");
    u128::from_str_radix(s.trim_start_matches("0x"), 16).expect("hex")
}

impl Anvil {
    async fn start() -> Option<Self> {
        let bin = anvil_bin()?;
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let child = Command::new(bin)
            .args([
                "--port",
                &port.to_string(),
                "--chain-id",
                &CHAIN_ID.to_string(),
                // Sepolia's fork. From Amsterdam (EIP-8037) a transfer that creates an account costs
                // more than the 21 000 gas the signing path gives a native transfer.
                "--hardfork",
                "osaka",
                "--silent",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let url = format!("http://127.0.0.1:{port}");
        let mut anvil = Self {
            child,
            rpc: HttpTransport::new(url.clone()).unwrap(),
            accounts: Vec::new(),
            url,
        };
        for _ in 0..100 {
            if let Ok(v) = anvil.rpc.call("eth_accounts", json!([])).await {
                anvil.accounts = v
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_str().unwrap().to_lowercase())
                    .collect();
                return Some(anvil);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("anvil did not answer on {}", anvil.url);
    }

    async fn rpc(&self, method: &str, params: Value) -> Value {
        self.rpc
            .call(method, params.clone())
            .await
            .unwrap_or_else(|e| panic!("{method} {params}: {e}"))
    }

    async fn head(&self) -> u64 {
        parse_hex(&self.rpc("eth_blockNumber", json!([])).await) as u64
    }

    async fn mine(&self, blocks: u64) {
        self.rpc("anvil_mine", json!([hex(u128::from(blocks))]))
            .await;
    }

    async fn balance(&self, address: &str) -> u128 {
        parse_hex(&self.rpc("eth_getBalance", json!([address, "latest"])).await)
    }

    /// Sends from an unlocked default account; Anvil mines it at once. The receipt.
    async fn send(&self, from: &str, to: Option<&str>, value: u128, data: &str) -> Value {
        let mut tx = json!({"from": from, "value": hex(value), "data": data});
        if let Some(to) = to {
            tx["to"] = json!(to);
        }
        let hash = self.rpc("eth_sendTransaction", json!([tx])).await;
        self.receipt(&hash).await
    }

    /// The receipt of a sent transaction, once mined (Anvil mines each one as it comes).
    async fn receipt(&self, hash: &Value) -> Value {
        for _ in 0..100 {
            let r = self.rpc("eth_getTransactionReceipt", json!([hash])).await;
            if !r.is_null() {
                return r;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("no receipt for {hash}");
    }

    async fn deploy(&self, from: &str, code: &str) -> String {
        let r = self.send(from, None, 0, code).await;
        assert_eq!(r["status"], "0x1", "deploy {r}");
        r["contractAddress"].as_str().unwrap().to_lowercase()
    }

    async fn snapshot(&self) -> Value {
        self.rpc("evm_snapshot", json!([])).await
    }

    async fn revert(&self, id: &Value) {
        assert_eq!(self.rpc("evm_revert", json!([id])).await, json!(true));
    }

    async fn token_balance(&self, token: &str, holder: &str) -> u128 {
        let data = format!("0x70a08231{:0>64}", holder.trim_start_matches("0x"));
        parse_hex(
            &self
                .rpc("eth_call", json!([{"to": token, "data": data}, "latest"]))
                .await,
        )
    }

    async fn mint(&self, from: &str, token: &str, to: &str, amount: u128) {
        let data = format!(
            "0x40c10f19{:0>64}{:064x}",
            to.trim_start_matches("0x"),
            amount
        );
        let r = self.send(from, Some(token), 0, &data).await;
        assert_eq!(r["status"], "0x1", "mint {r}");
    }
}

// --- Postgres reads --------------------------------------------------------------------------

async fn text(app: &App, sql: &str, args: &[&str]) -> Option<String> {
    let mut q = sqlx::query_scalar::<_, Option<String>>(sql);
    for a in args {
        q = q.bind(*a);
    }
    q.fetch_optional(app.pool()).await.unwrap().flatten()
}

async fn count(app: &App, sql: &str, args: &[&str]) -> i64 {
    let mut q = sqlx::query_scalar::<_, i64>(sql);
    for a in args {
        q = q.bind(*a);
    }
    q.fetch_one(app.pool()).await.unwrap()
}

async fn exec(app: &App, sql: &str, args: &[&str]) {
    let mut q = sqlx::query(sql);
    for a in args {
        q = q.bind(*a);
    }
    q.execute(app.pool()).await.unwrap();
}

/// A member's real `funding` balance of an asset (`available` or `locked`), minor units.
async fn funding(app: &App, user: &str, asset: &str, sub: &str) -> i128 {
    text(
        app,
        "SELECT b.balance::text FROM ledger_accounts a JOIN ledger_balances b ON b.account_id = a.id \
         WHERE a.owner_user_id = $1::uuid AND a.asset_id = $2::uuid AND a.book = 'real' \
           AND a.wallet_type = 'funding' AND a.sub_balance = $3::ledger_sub_balance",
        &[user, asset, sub],
    )
    .await
    .map_or(0, |s| s.parse().unwrap())
}

async fn deposit_status(app: &App, user: &str, chain_amount: u128) -> Option<String> {
    text(
        app,
        "SELECT status::text FROM wallet_deposits WHERE user_id = $1::uuid AND chain_id = 11155111 \
         AND chain_amount = $2::numeric",
        &[user, &chain_amount.to_string()],
    )
    .await
}

async fn withdrawal_status(app: &App, id: &str) -> String {
    text(
        app,
        "SELECT status::text FROM wallet_withdrawals WHERE id = $1::uuid",
        &[id],
    )
    .await
    .unwrap()
}

async fn outbox(app: &App, topic: &str, needle: &str) -> i64 {
    count(
        app,
        "SELECT count(*) FROM outbox_events WHERE topic = $1 AND payload::text LIKE '%' || $2 || '%'",
        &[topic, needle],
    )
    .await
}

/// The wallet rows of chain 11155111 an earlier run left: withdrawals and sweep-path transactions
/// removed, deposits closed, swept and flagged, cursor, window, nonces and alerts removed. A fresh Anvil
/// starts at block 0 with nonce 0. Run the suite on a test database only.
async fn reset_chain(app: &App) {
    for sql in [
        // A fresh chain reuses the hot wallet's nonces and hashes: the unique indexes of the
        // signed transactions would refuse them.
        "DELETE FROM wallet_withdrawals WHERE chain_id = 11155111",
        "DELETE FROM wallet_sweeps WHERE chain_id = 11155111",
        "UPDATE wallet_deposits SET status = 'dropped', updated_at = now() \
         WHERE chain_id = 11155111 AND status = 'seen'",
        "UPDATE wallet_deposits SET swept_at = now() WHERE chain_id = 11155111 AND swept_at IS NULL",
        // Their blocks are not on the new chain: flagged now, so this run alerts only its own.
        "UPDATE wallet_deposits SET reorged_at = now() WHERE chain_id = 11155111 \
         AND status = 'credited' AND reorged_at IS NULL",
        "DELETE FROM wallet_chain_cursors WHERE chain_id = 11155111",
        "DELETE FROM wallet_chain_blocks WHERE chain_id = 11155111",
        "DELETE FROM wallet_nonces WHERE chain_id = 11155111",
        "DELETE FROM wallet_reconciliation_alerts WHERE chain_id = 11155111",
        "DELETE FROM wallet_hot_wallet_alerts WHERE chain_id = 11155111",
    ] {
        exec(app, sql, &[]).await;
    }
}

// --- Members ---------------------------------------------------------------------------------

fn device() -> Value {
    json!({"deviceId": oxb_kernel_core::ids::new_string(), "platform": "IOS", "deviceName": "Test phone", "appVersion": "1.0.0"})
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

struct Member {
    id: String,
    token: String,
    email: String,
}

/// A member signed in through the email OTP operations, consent given.
async fn sign_in(app: &App, tag: &str) -> Member {
    let email = oxb_kernel_testkit::email(tag);
    let r = app
        .call(
            "POST",
            "/v1/auth/email-otp",
            None,
            Some(json!({"email": email})),
        )
        .await;
    assert_eq!(r.status, 200, "requestEmailOtp {:?}", r.body);
    let challenge = r.body["challenge"]["challengeId"]
        .as_str()
        .unwrap()
        .to_owned();
    let code = code_of(app, &challenge).await;
    let r = app
        .call(
            "POST",
            "/v1/auth/email-otp/verify",
            None,
            Some(json!({"challengeId": challenge, "code": code, "device": device(), "consent": {"termsVersion": "1", "privacyVersion": "1"}})),
        )
        .await;
    assert_eq!(r.status, 200, "verifyEmailOtp {:?}", r.body);
    Member {
        id: r.body["session"]["user"]["id"].as_str().unwrap().to_owned(),
        token: r.body["session"]["accessToken"]
            .as_str()
            .unwrap()
            .to_owned(),
        email,
    }
}

/// The member's step-up (SEC-9) through `requestStepUpOtp` and `verifyStepUpOtp`.
async fn step_up(app: &App, m: &Member) {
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
    let challenge = r.body["challenge"]["challengeId"]
        .as_str()
        .unwrap()
        .to_owned();
    let code = code_of(app, &challenge).await;
    let r = app
        .call(
            "POST",
            "/v1/auth/step-up/verify",
            Some(&m.token),
            Some(json!({"challengeId": challenge, "code": code})),
        )
        .await;
    assert_eq!(r.status, 200, "verifyStepUpOtp {:?}", r.body);
}

async fn deposit_address(app: &App, m: &Member, asset: &str) -> String {
    let r = app
        .call(
            "GET",
            &format!("/v1/wallet/deposit-address?asset={asset}"),
            Some(&m.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "depositAddress {:?}", r.body);
    r.body["address"].as_str().unwrap().to_lowercase()
}

async fn withdraw(app: &App, m: &Member, amount: u128, to: &str, key: &str) -> Resp {
    app.call(
        "POST",
        "/v1/wallet/withdrawals",
        Some(&m.token),
        Some(json!({"asset": "ETH", "chainId": CHAIN_ID, "amount": amount.to_string(), "address": to, "idempotencyKey": key})),
    )
    .await
}

async fn approve(app: &App, token: &str, id: &str) -> Resp {
    app.call(
        "POST",
        &format!("/v1/admin/wallet/withdrawals/{id}/approve"),
        Some(token),
        None,
    )
    .await
}

// --- The use cases on the app's Deps ---------------------------------------------------------

fn cases(app: &App, start_block: u64, tolerance: u64) -> UseCases {
    let deps = &app.rt.deps;
    let chain = Arc::new(EvmChain::new(&deps.config.chain));
    UseCases::new(Components {
        repo: Arc::new(PgStore),
        deposits: Arc::new(PgStore),
        deposit_keys: Some(Arc::new(DepositKeys::parse(DEV_XPUB).unwrap())),
        watch_store: Arc::new(PgStore),
        chain: chain.clone(),
        watch: WatchSettings {
            batch_blocks: 100,
            start_block: Some(start_block),
        },
        writer: chain,
        send_store: Arc::new(PgStore),
        sweep_store: Arc::new(PgStore),
        recon_store: Arc::new(PgStore),
        recon: ReconSettings {
            cold_address: None,
            tolerance,
        },
        signer: deps.signer.clone(),
        db: deps.db.clone(),
        clock: deps.clock.clone(),
        jobs: deps.jobs.clone(),
        events: deps.events.clone(),
        audit: deps.audit.clone(),
        guards: deps.guards.clone(),
        providers: Providers {
            funds: Arc::new(WalletLedger::new(deps)),
            step_up: Arc::new(WalletAuth::new(deps)),
            members: Arc::new(WalletUsers::new(deps)),
            trades: Arc::new(NoTrades),
            staff: Arc::new(WalletAdmin),
        },
    })
}

/// A per-run offset in wei, so transaction hashes (and deposit keys) differ from earlier runs on
/// a fresh chain.
fn salt() -> u128 {
    oxb_kernel_core::ids::new().as_u128() % 1_000_000_000_000
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wallet_end_to_end_on_anvil() {
    if oxb_kernel_testkit::migrated_db().await.is_none() {
        return;
    }
    let Some(anvil) = Anvil::start().await else {
        eprintln!("skipped: no anvil binary (ANVIL_BIN, PATH or ~/.foundry/bin)");
        return;
    };
    let db_url = std::env::var("TEST_DATABASE_URL").unwrap();
    let app = admin_common::app_with(&[
        ("DATABASE_URL", db_url.as_str()),
        ("AUTH_OTP_SECRET", OTP_SECRET),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
        ("SIGNER", "mock"),
        ("WALLET_DEPOSIT_XPUB", DEV_XPUB),
        ("CHAIN_RPC_URL", anvil.url.as_str()),
        ("CHAIN_ID", "11155111"),
    ])
    .await
    .unwrap();
    reset_chain(&app).await;
    let start = anvil.head().await;
    let wallet = cases(&app, start, 0);
    let signer = app.rt.deps.signer.clone();
    let accounts = anvil.accounts.clone();
    let (hot, funder, noise, deployer, recipient) = (
        accounts[0].clone(),
        accounts[1].clone(),
        accounts[2].clone(),
        accounts[3].clone(),
        accounts[5].clone(),
    );

    // WAL-30, WAL-10: the mock signer's hot wallet is Anvil account 0, and the dev xpub derives
    // the mock signer's deposit keys.
    assert_eq!(signer.address(KeyRef::Hot).await.unwrap().to_hex(), hot);
    let keys = DepositKeys::parse(DEV_XPUB).unwrap();
    for i in [0u32, 1, 7, 1000] {
        assert_eq!(
            keys.address(i).unwrap().to_lowercase(),
            signer.address(KeyRef::Deposit(i)).await.unwrap().to_hex(),
            "deposit index {i}"
        );
    }

    // The ERC-20 test token and its network; the knobs this run turns on, off again at the end.
    let token = anvil.deploy(&deployer, TOKEN_CODE).await;
    exec(
        &app,
        "INSERT INTO asset_networks (id, asset_id, chain_id, kind, contract_address, decimals, \
           min_deposit, min_withdraw, withdraw_fee, confirmations, deposit_enabled, withdraw_enabled, \
           sweep_min, updated_at) \
         VALUES ($1::uuid, $2::uuid, 11155111, 'erc20', $3, 6, 1, 1, 0, 2, true, false, 1000000, now()) \
         ON CONFLICT (asset_id, chain_id) DO UPDATE SET kind = 'erc20', contract_address = $3, \
           decimals = 6, min_deposit = 1, confirmations = 2, deposit_enabled = true, \
           withdraw_enabled = false, sweep_min = 1000000, hot_wallet_max = NULL, updated_at = now()",
        &[&oxb_kernel_core::ids::new_string(), USDT_ASSET, &token],
    )
    .await;
    exec(
        &app,
        "UPDATE asset_networks SET sweep_min = 10000000000000000, hot_wallet_max = 1000000000000000000 \
         WHERE id = $1::uuid",
        &[ETH_NETWORK],
    )
    .await;
    exec(
        &app,
        "UPDATE assets SET withdraw_dual_threshold = 500000000000000000 WHERE id = $1::uuid",
        &[ETH_ASSET],
    )
    .await;

    // --- Deposit detection with confirmations (WAL-11) ---------------------------------------
    let alice = sign_in(&app, "anvil-alice").await;
    let alice_addr = deposit_address(&app, &alice, "ETH").await;
    let dep = 2 * ETH + salt();
    let r = anvil.send(&funder, Some(&alice_addr), dep, "0x").await;
    assert_eq!(r["status"], "0x1");
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposit_status(&app, &alice.id, dep).await.as_deref(),
        Some("seen")
    );
    assert_eq!(funding(&app, &alice.id, ETH_ASSET, "available").await, 0);
    anvil.mine(10).await; // 11 confirmations: one short of 12
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposit_status(&app, &alice.id, dep).await.as_deref(),
        Some("seen")
    );
    anvil.mine(1).await;
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposit_status(&app, &alice.id, dep).await.as_deref(),
        Some("credited")
    );
    assert_eq!(
        funding(&app, &alice.id, ETH_ASSET, "available").await,
        dep as i128
    );
    anvil.mine(3).await;
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        funding(&app, &alice.id, ETH_ASSET, "available").await,
        dep as i128,
        "a deposit is credited once"
    );

    // --- A reorg drops a seen deposit (WAL-12) -----------------------------------------------
    let bob = sign_in(&app, "anvil-bob").await;
    let bob_addr = deposit_address(&app, &bob, "ETH").await;
    let snap = anvil.snapshot().await;
    let dropped = ETH / 2 + salt();
    anvil.send(&funder, Some(&bob_addr), dropped, "0x").await;
    anvil.mine(2).await;
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposit_status(&app, &bob.id, dropped).await.as_deref(),
        Some("seen")
    );
    anvil.revert(&snap).await;
    // Other blocks at the same heights: a transfer between two outside accounts.
    anvil
        .send(&noise, Some(&accounts[4]), salt() + 1, "0x")
        .await;
    anvil.mine(4).await;
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposit_status(&app, &bob.id, dropped).await.as_deref(),
        Some("dropped")
    );
    assert_eq!(funding(&app, &bob.id, ETH_ASSET, "available").await, 0);

    // --- A reorg flags a credited deposit and alerts (WAL-12) --------------------------------
    let snap = anvil.snapshot().await;
    let reorged = ETH / 4 + salt();
    anvil.send(&funder, Some(&bob_addr), reorged, "0x").await;
    anvil.mine(12).await;
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposit_status(&app, &bob.id, reorged).await.as_deref(),
        Some("credited")
    );
    let deposit_id = text(
        &app,
        "SELECT id::text FROM wallet_deposits WHERE user_id = $1::uuid AND chain_amount = $2::numeric",
        &[&bob.id, &reorged.to_string()],
    )
    .await
    .unwrap();
    anvil.revert(&snap).await;
    anvil
        .send(&noise, Some(&accounts[4]), salt() + 2, "0x")
        .await;
    anvil.mine(16).await;
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        count(
            &app,
            "SELECT count(*) FROM wallet_deposits WHERE id = $1::uuid AND reorged_at IS NOT NULL \
             AND status = 'credited'",
            &[&deposit_id],
        )
        .await,
        1,
        "a credited deposit is flagged, not reversed"
    );
    assert_eq!(outbox(&app, "wallet.depositReorged", &deposit_id).await, 1);
    assert_eq!(
        funding(&app, &bob.id, ETH_ASSET, "available").await,
        reorged as i128,
        "the balance stays until a staff adjustment"
    );
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        outbox(&app, "wallet.depositReorged", &deposit_id).await,
        1,
        "alerted once"
    );

    // --- A withdrawal: step-up, four-eyes, mock signer, broadcast, confirm (WAL-21, WAL-22) ---
    let amount = 6 * ETH / 10 + salt();
    let fee: u128 = 500_000_000_000_000;
    let key = oxb_kernel_core::ids::new_string();
    let r = withdraw(&app, &alice, amount, &recipient, &key).await;
    assert_eq!(
        (r.status, r.code()),
        (403, "STEP_UP_REQUIRED"),
        "{:?}",
        r.body
    );
    step_up(&app, &alice).await;
    let r = withdraw(&app, &alice, amount, &recipient, &key).await;
    assert_eq!(r.status, 201, "createWithdrawal {:?}", r.body);
    let wid = r.body["withdrawal"]["id"].as_str().unwrap().to_owned();
    assert_eq!(withdrawal_status(&app, &wid).await, "requested");
    let r = withdraw(&app, &alice, amount, &recipient, &key).await;
    assert_eq!(
        r.body["withdrawal"]["id"].as_str(),
        Some(wid.as_str()),
        "an idempotent repeat returns the first request"
    );
    assert_eq!(
        funding(&app, &alice.id, ETH_ASSET, "locked").await,
        (amount + fee) as i128
    );
    assert_eq!(
        funding(&app, &alice.id, ETH_ASSET, "available").await,
        (dep - amount - fee) as i128
    );
    // Nothing is signed before approval.
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(withdrawal_status(&app, &wid).await, "requested");

    let first = app.staff("admin").await;
    let second = app.staff("admin").await;
    let r = approve(&app, &first.token, &wid).await;
    assert_eq!(r.status, 200, "first approval {:?}", r.body);
    assert_eq!(withdrawal_status(&app, &wid).await, "requested");
    let r = approve(&app, &first.token, &wid).await;
    assert_eq!(r.code(), "SECOND_APPROVER_REQUIRED", "{:?}", r.body);
    let r = approve(&app, &second.token, &wid).await;
    assert_eq!(r.status, 200, "second approval {:?}", r.body);
    assert_eq!(withdrawal_status(&app, &wid).await, "approved");

    let before = anvil.balance(&recipient).await;
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(withdrawal_status(&app, &wid).await, "broadcast");
    let tx_hash = text(
        &app,
        "SELECT tx_hash FROM wallet_withdrawals WHERE id = $1::uuid AND signed_tx IS NOT NULL \
         AND from_address = $2",
        &[&wid, &hot],
    )
    .await
    .expect("the signed transaction is stored with the hot wallet as sender");
    let receipt = anvil.receipt(&json!(tx_hash)).await;
    assert_eq!(receipt["status"], "0x1");
    assert_eq!(anvil.balance(&recipient).await - before, amount);
    assert_eq!(
        count(
            &app,
            "SELECT count(*) FROM admin_audit_events WHERE action = 'wallet.withdrawal.sign' AND entity_id = $1",
            &[&wid],
        )
        .await,
        1
    );
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(
        withdrawal_status(&app, &wid).await,
        "broadcast",
        "not final yet"
    );
    anvil.mine(12).await;
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(withdrawal_status(&app, &wid).await, "confirmed");
    assert_eq!(funding(&app, &alice.id, ETH_ASSET, "locked").await, 0);
    assert_eq!(
        funding(&app, &alice.id, ETH_ASSET, "available").await,
        (dep - amount - fee) as i128,
        "the hold is captured"
    );

    // --- A reverted withdrawal fails and releases its hold (WAL-21) --------------------------
    let reverter = anvil.deploy(&deployer, REVERTER_CODE).await;
    let small = ETH / 10 + salt();
    let available = funding(&app, &alice.id, ETH_ASSET, "available").await;
    let r = withdraw(
        &app,
        &alice,
        small,
        &reverter,
        &oxb_kernel_core::ids::new_string(),
    )
    .await;
    assert_eq!(r.status, 201, "createWithdrawal {:?}", r.body);
    let rid = r.body["withdrawal"]["id"].as_str().unwrap().to_owned();
    let r = approve(&app, &first.token, &rid).await;
    assert_eq!(
        r.status, 200,
        "single approval below the dual threshold {:?}",
        r.body
    );
    assert_eq!(withdrawal_status(&app, &rid).await, "approved");
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(withdrawal_status(&app, &rid).await, "broadcast");
    anvil.mine(12).await;
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(withdrawal_status(&app, &rid).await, "failed");
    assert_eq!(funding(&app, &alice.id, ETH_ASSET, "locked").await, 0);
    assert_eq!(
        funding(&app, &alice.id, ETH_ASSET, "available").await,
        available,
        "the hold is released"
    );

    // --- Sweeps with an ERC-20 gas top-up, and the hot wallet limit (WAL-33, WAL-34) ---------
    let carol = sign_in(&app, "anvil-carol").await;
    let carol_addr = deposit_address(&app, &carol, "USDT").await;
    let usdt = 250_000_000 + salt() % 1_000_000;
    anvil.mint(&deployer, &token, &carol_addr, usdt).await;
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposit_status(&app, &carol.id, usdt).await.as_deref(),
        Some("seen")
    );
    anvil.mine(1).await;
    wallet.run_chain_watch().await.unwrap();
    assert_eq!(
        deposit_status(&app, &carol.id, usdt).await.as_deref(),
        Some("credited")
    );
    assert_eq!(
        funding(&app, &carol.id, USDT_ASSET, "available").await,
        usdt as i128
    );
    assert_eq!(anvil.balance(&carol_addr).await, 0, "no gas yet");

    let hot_usdt_before = anvil.token_balance(&token, &hot).await;
    for _ in 0..6 {
        wallet.run_sweep().await.unwrap();
        anvil.mine(12).await;
        let open = count(
            &app,
            "SELECT count(*) FROM wallet_deposits WHERE chain_id = 11155111 AND status = 'credited' \
             AND swept_at IS NULL",
            &[],
        )
        .await;
        if open == 0 {
            break;
        }
    }
    let sweeps = |kind: &'static str, address: String| {
        let app = &app;
        async move {
            count(
                app,
                "SELECT count(*) FROM wallet_sweeps WHERE chain_id = 11155111 AND kind = $1::wallet_sweep_kind \
                 AND deposit_address = $2 AND status = 'confirmed' AND gas_entry_id IS NOT NULL",
                &[kind, &address],
            )
            .await
        }
    };
    assert_eq!(
        sweeps("gas_top_up", carol_addr.clone()).await,
        1,
        "one top-up"
    );
    assert_eq!(sweeps("sweep", carol_addr.clone()).await, 1, "token swept");
    assert_eq!(sweeps("sweep", alice_addr.clone()).await, 1, "coin swept");
    assert_eq!(anvil.token_balance(&token, &carol_addr).await, 0);
    assert_eq!(
        anvil.token_balance(&token, &hot).await - hot_usdt_before,
        usdt
    );
    assert!(
        anvil.balance(&alice_addr).await < ETH / 100,
        "the coin left the deposit address"
    );
    assert_eq!(
        count(
            &app,
            "SELECT count(*) FROM wallet_deposits WHERE chain_id = 11155111 AND status = 'credited' \
             AND swept_at IS NULL",
            &[],
        )
        .await,
        0,
        "every credited deposit is swept (the reorged one's coin is gone: marked)"
    );
    assert_eq!(
        funding(&app, &carol.id, USDT_ASSET, "available").await,
        usdt as i128,
        "no member balance moves"
    );
    let alerts = outbox(&app, "wallet.hotWalletOverLimit", ETH_NETWORK).await;
    assert!(
        alerts >= 1,
        "10000 ETH on the hot wallet is above its 1 ETH limit"
    );
    assert_eq!(
        count(
            &app,
            "SELECT count(*) FROM wallet_hot_wallet_alerts WHERE network_id = $1::uuid",
            &[ETH_NETWORK],
        )
        .await,
        1
    );
    wallet.run_sweep().await.unwrap();
    assert_eq!(
        outbox(&app, "wallet.hotWalletOverLimit", ETH_NETWORK).await,
        alerts,
        "one alert per excursion"
    );

    // --- Chain reconciliation drift alert (WAL-27, WAL-35) -----------------------------------
    let drifted_before = outbox(&app, "wallet.chainDrifted", ETH_NETWORK).await;
    wallet.run_chain_reconcile().await.unwrap();
    let row = sqlx::query_as::<_, (String, String)>(
        "SELECT liabilities::text, on_chain::text FROM wallet_reconciliation_alerts \
         WHERE network_id = $1::uuid",
    )
    .bind(ETH_NETWORK)
    .fetch_one(app.pool())
    .await
    .expect("the hot wallet's 10000 ETH drifts from the ledger");
    assert_eq!(
        outbox(&app, "wallet.chainDrifted", ETH_NETWORK).await,
        drifted_before + 1
    );
    wallet.run_chain_reconcile().await.unwrap();
    assert_eq!(
        outbox(&app, "wallet.chainDrifted", ETH_NETWORK).await,
        drifted_before + 1,
        "raised once per excursion"
    );
    // Back within tolerance: the hot wallet holds exactly what the ledger owes, less unswept.
    let liabilities: u128 = row.0.parse().unwrap();
    let on_chain: u128 = row.1.parse().unwrap();
    let unswept = on_chain - anvil.balance(&hot).await;
    anvil
        .rpc("anvil_setBalance", json!([hot, hex(liabilities - unswept)]))
        .await;
    wallet.run_chain_reconcile().await.unwrap();
    assert_eq!(
        count(
            &app,
            "SELECT count(*) FROM wallet_reconciliation_alerts WHERE network_id = $1::uuid",
            &[ETH_NETWORK],
        )
        .await,
        0,
        "the alert clears when the drift is back within"
    );
    // A hot wallet short of the ledger raises one alert and one event again, with a negative drift.
    anvil
        .rpc(
            "anvil_setBalance",
            json!([hot, hex(liabilities - unswept - 1_000)]),
        )
        .await;
    wallet.run_chain_reconcile().await.unwrap();
    wallet.run_chain_reconcile().await.unwrap();
    assert_eq!(
        text(
            &app,
            "SELECT drift::text FROM wallet_reconciliation_alerts WHERE network_id = $1::uuid",
            &[ETH_NETWORK],
        )
        .await
        .as_deref(),
        Some("-1000")
    );
    assert_eq!(
        outbox(&app, "wallet.chainDrifted", ETH_NETWORK).await,
        drifted_before + 2
    );

    // The knobs of this run, off again.
    exec(
        &app,
        "UPDATE asset_networks SET sweep_min = NULL, hot_wallet_max = NULL WHERE id = $1::uuid",
        &[ETH_NETWORK],
    )
    .await;
    exec(
        &app,
        "UPDATE asset_networks SET deposit_enabled = false, sweep_min = NULL \
         WHERE asset_id = $1::uuid AND chain_id = 11155111",
        &[USDT_ASSET],
    )
    .await;
    exec(
        &app,
        "UPDATE assets SET withdraw_dual_threshold = NULL WHERE id = $1::uuid",
        &[ETH_ASSET],
    )
    .await;
}
