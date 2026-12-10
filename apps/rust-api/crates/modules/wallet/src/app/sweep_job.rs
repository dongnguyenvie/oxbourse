//! Sweeps and the hot wallet limit (WAL-23, WAL-24, WAL-33, WAL-34): job `wallet.sweep`. Each
//! pass, on the chain of `CHAIN_RPC_URL`:
//!
//! 1. **Follow** the open sweep-path transactions, oldest first: send a `signed` one (the stored
//!    bytes), send a `broadcast` one again while it is not mined, and close a mined one once final:
//!    `confirmed`, or `failed` when it reverted; either way the gas it paid is posted (a `fee`
//!    entry from `fees` to `hot_wallet:<coin>`), and a confirmed sweep marks the deposits it moved.
//! 2. **Alert** when the hot wallet holds more of an asset than the network's `hot_wallet_max`:
//!    once per excursion, `wallet.hotWalletOverLimit` and an error log; staff move the excess to
//!    cold storage by hand (WAL-23).
//! 3. **Sweep** deposit addresses whose unswept credited deposits of a network reach its
//!    `sweep_min` (and whose balance on chain still does): a native coin is sent to the hot wallet
//!    less its gas; an ERC-20 balance is sent with a `transfer` once the address holds the coin
//!    to pay its gas, the hot wallet topping it up first (the sweep follows in a later pass, after
//!    the top-up is confirmed).
//!
//! Every transaction is signed through the [`Signer`](oxb_infra_signer::Signer) (audited by the
//! signer, WAL-32) with a nonce of the sending address's allocator row (`wallet_nonces`, locked
//! `FOR UPDATE`, WAL-25), and stored before it is sent; one deposit address has at most one open
//! transaction. No member balance changes (WAL-24).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_queue::{JobError, JobResult};
use oxb_infra_signer::{Address, Eip1559Tx, KeyRef, SignAudit, SignPurpose, SignRequest};
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::{Conn, DbError};
use oxb_kernel_money::{Amount, Scale, to_display};
use oxb_mod_wallet_port::HotWalletOverLimit;
use uuid::Uuid;

use super::UseCases;
use super::withdrawal_send_job::SendOutcome;
use crate::domain::{
    ERROR_MAX, GasAsset, HotLimit, NetworkKind, SWEEP_BATCH, Sweep, SweepCandidate, SweepKind,
    SweepNetwork, SweepStatus, TxCall, address_bytes, fee_caps, gas_limit, gas_paid, is_final,
    ledger_amount, native_sweep_value, next_nonce, over_hot_limit, rebroadcast_due, token_gas,
    withdrawal_call,
};

/// Open sweep-path transactions one pass follows at most.
const OPEN_BATCH: i64 = 100;

/// The gas a mined transaction of the exchange paid, in ledger minor units of the chain's coin:
/// a sweep-path one (WAL-33) or a withdrawal (WAL-22). Posted under key `<reference>:gas`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainGas {
    /// `sweep:<id>` or `withdrawal:<id>`.
    pub reference: String,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub amount: Amount,
}

/// The deposits a sweep moved: the unswept `seen` or `credited` deposits of the asset to the
/// address up to block `up_to`, marked by `sweep_id` (or by nothing when the chain no longer
/// shows their coins).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SweepMark<'a> {
    pub chain_id: i64,
    pub deposit_address: &'a str,
    pub asset_id: Uuid,
    pub up_to: u64,
    pub sweep_id: Option<Uuid>,
}

/// The sweep path's tables: `wallet_sweeps`, the sweep marks of `wallet_deposits`, the
/// thresholds of `asset_networks` and `wallet_hot_wallet_alerts`. Addresses are lowercase `0x`
/// hex.
#[async_trait]
pub trait SweepStore: Send + Sync {
    /// Up to `limit` `signed` or `broadcast` transactions of `chain_id`, oldest first.
    async fn open_sweeps(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        limit: i64,
    ) -> Result<Vec<Sweep>, DbError>;
    /// A sweep-path transaction, read without a lock.
    async fn sweep(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<Sweep>, DbError>;
    /// A sweep-path transaction locked `FOR UPDATE`.
    async fn lock_sweep(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<Sweep>, DbError>;
    /// Whether the deposit address has a `signed` or `broadcast` transaction.
    async fn open_for_address(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        deposit_address: &str,
    ) -> Result<bool, DbError>;
    /// Stores a signed transaction (WAL-25: before it is sent).
    async fn insert_sweep(&self, conn: Conn<'_>, s: &Sweep) -> Result<(), DbError>;
    /// Records a send: one more attempt and the node's refusal (`None` when it was taken, which
    /// also sets the send time and moves a `signed` one to `broadcast`).
    async fn record_sweep_send(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        now: DateTime<Utc>,
        error: Option<&str>,
    ) -> Result<(), DbError>;
    /// Records the block a transaction was mined in.
    async fn set_sweep_mined(&self, conn: Conn<'_>, id: Uuid, block: u64) -> Result<(), DbError>;
    /// Closes a transaction as `confirmed` or `failed` with the wei it paid and its gas entry.
    async fn close_sweep(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        status: SweepStatus,
        gas_fee: Option<u128>,
        gas_entry_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Marks the unswept `seen` or `credited` deposits of the asset to the address up to block
    /// `up_to` as swept (by `sweep_id`, or by nothing when the chain no longer shows the coins);
    /// how many.
    async fn mark_swept(
        &self,
        conn: Conn<'_>,
        mark: &SweepMark<'_>,
        now: DateTime<Utc>,
    ) -> Result<u64, DbError>;
    /// Up to `limit` (deposit address, network) pairs of `chain_id` whose unswept credited
    /// deposits add up to the network's `sweep_min` and with no open transaction, oldest unswept
    /// deposit first.
    /// The deposits are matched to `networks` (the registry's networks of the chain with a
    /// `sweep_min`, WAL-2) by asset and token.
    async fn sweep_candidates(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        networks: &[SweepNetwork],
        limit: i64,
    ) -> Result<Vec<SweepCandidate>, DbError>;
    /// Opens the alert of a network above its limit; `false` when it is already open.
    async fn raise_hot_alert(
        &self,
        conn: Conn<'_>,
        limit: &HotLimit,
        chain_id: i64,
        balance: Amount,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    /// Closes the alert of a network back within its limit; whether one was open.
    async fn clear_hot_alert(&self, conn: Conn<'_>, network_id: Uuid) -> Result<bool, DbError>;
}

/// What one pass did, for its log line.
#[derive(Debug, Default)]
struct Tally {
    swept: u32,
    topped_up: u32,
    sent: u32,
    confirmed: u32,
    failed: u32,
    alerts: u32,
    errors: u32,
}

/// What signing for a candidate did.
enum Signed {
    Sweep(Uuid),
    TopUp(Uuid),
    Skipped,
}

/// What following a `broadcast` transaction did.
enum Tracked {
    Confirmed,
    Failed,
    Waiting,
}

/// A transaction to sign for a deposit address.
struct Plan<'a> {
    kind: SweepKind,
    candidate: &'a SweepCandidate,
    /// The asset it moves (the swept asset, or the coin for a top-up).
    asset_id: Uuid,
    key: KeyRef,
    from: String,
    /// The beneficiary: the hot wallet, or the deposit address for a top-up.
    to: [u8; 20],
    call: TxCall,
    /// What `wallet_sweeps.value` records.
    value: u128,
    gas: u64,
    tip: u128,
    max_fee: u128,
    head: u64,
    /// The amount as the signer's audit shows it.
    audit_amount: String,
}

fn clip(s: &str) -> String {
    s.chars().take(ERROR_MAX).collect()
}

/// A chain amount as the ledger shows it, with the asset (signer audit, WAL-32).
fn display(chain: u128, scale: u8, decimals: u8, code: &str) -> String {
    match (ledger_amount(chain, scale, decimals), Scale::new(scale)) {
        (Some(a), Ok(s)) => format!("{} {code}", to_display(a, s)),
        _ => format!("{chain} base units {code}"),
    }
}

impl UseCases {
    /// One pass of `wallet.sweep` (module doc). A step that fails is logged and left for the next
    /// pass; the others go on.
    pub async fn run_sweep(&self) -> JobResult {
        let Some(chain_id) = self
            .writer
            .chain_id()
            .await
            .map_err(|e| JobError::retry(e.to_string()))?
        else {
            return Ok(());
        };
        let chain_id = i64::try_from(chain_id).map_err(|e| JobError::permanent(e.to_string()))?;
        let hot = self
            .signer
            .address(KeyRef::Hot)
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let mut t = Tally::default();

        let open = self
            .sweep_store
            .open_sweeps(self.db.conn(), chain_id, OPEN_BATCH)
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        for s in open {
            let step = match s.status {
                SweepStatus::Signed => self.broadcast_sweep(s.id).await.map(|sent| {
                    t.sent += u32::from(sent);
                }),
                SweepStatus::Broadcast => self.track_sweep(s.id).await.map(|r| match r {
                    Tracked::Confirmed => t.confirmed += 1,
                    Tracked::Failed => t.failed += 1,
                    Tracked::Waiting => {}
                }),
                _ => Ok(()),
            };
            if let Err(e) = step {
                t.errors += 1;
                tracing::error!(sweep_id = %s.id, error = %e, "wallet: sweep step failed");
            }
        }

        match self.check_hot_limits(chain_id, &hot.to_hex()).await {
            Ok(n) => t.alerts += n,
            Err(e) => {
                t.errors += 1;
                tracing::error!(chain_id, error = %e, "wallet: hot wallet limit check failed");
            }
        }

        let registry = self
            .registry()
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let networks = registry
            .sweep_networks(chain_id)
            .map_err(|e| JobError::retry(e.to_string()))?;
        let mut candidates = if networks.is_empty() {
            Vec::new()
        } else {
            self.sweep_store
                .sweep_candidates(self.db.conn(), chain_id, &networks, SWEEP_BATCH)
                .await
                .map_err(|e| JobError::retry(e.to_string()))?
        };
        // Token sweeps first: an address with both waits on its token sweep, so a native sweep
        // never takes the coin a confirmed top-up just sent for it.
        candidates.sort_by_key(|c| matches!(c.kind, NetworkKind::Native));
        if !candidates.is_empty() {
            let gas_asset = registry
                .gas_asset(chain_id)
                .map_err(|e| JobError::retry(e.to_string()))?;
            for c in &candidates {
                match self
                    .sweep_address(chain_id, c, hot.0, gas_asset.as_ref())
                    .await
                {
                    Ok(Signed::Sweep(id)) => {
                        t.swept += 1;
                        match self.broadcast_sweep(id).await {
                            Ok(sent) => t.sent += u32::from(sent),
                            Err(e) => {
                                t.errors += 1;
                                tracing::error!(sweep_id = %id, error = %e, "wallet: sweep step failed");
                            }
                        }
                    }
                    Ok(Signed::TopUp(id)) => {
                        t.topped_up += 1;
                        match self.broadcast_sweep(id).await {
                            Ok(sent) => t.sent += u32::from(sent),
                            Err(e) => {
                                t.errors += 1;
                                tracing::error!(sweep_id = %id, error = %e, "wallet: sweep step failed");
                            }
                        }
                    }
                    Ok(Signed::Skipped) => {}
                    Err(e) => {
                        t.errors += 1;
                        tracing::error!(
                            address = %c.deposit_address,
                            network_id = %c.network_id,
                            error = %e,
                            "wallet: sweep signing failed"
                        );
                    }
                }
            }
        }
        tracing::info!(
            chain_id,
            swept = t.swept,
            topped_up = t.topped_up,
            sent = t.sent,
            confirmed = t.confirmed,
            failed = t.failed,
            alerts = t.alerts,
            errors = t.errors,
            "wallet: sweep ok"
        );
        Ok(())
    }

    /// Signs what a candidate needs next: its sweep, or the gas top-up an ERC-20 sweep waits for.
    async fn sweep_address(
        &self,
        chain_id: i64,
        c: &SweepCandidate,
        hot: [u8; 20],
        gas_asset: Option<&GasAsset>,
    ) -> Result<Signed, AppError> {
        let index = c.deposit_index;
        let signer_address = self
            .signer
            .address(KeyRef::Deposit(index))
            .await
            .map_err(AppError::internal)?;
        if signer_address.to_hex() != c.deposit_address {
            return Err(AppError::internal(
                "the signer's deposit key does not match the stored deposit address",
            ));
        }
        let head = self.writer.head().await?;
        let balance = match &c.kind {
            NetworkKind::Native => self.writer.native_balance(&c.deposit_address).await?,
            NetworkKind::Erc20 { contract } => {
                self.writer
                    .token_balance(contract, &c.deposit_address)
                    .await?
            }
        };
        let held = ledger_amount(balance, c.scale, c.decimals)
            .ok_or_else(|| AppError::internal("deposit address balance out of range"))?;
        if held.minor() < c.sweep_min.minor() {
            // The credited coins are no longer there (an earlier sweep took them): mark them so
            // the address stops coming back; new deposits make it a candidate again.
            let marked = self
                .sweep_store
                .mark_swept(
                    self.db.conn(),
                    &SweepMark {
                        chain_id,
                        deposit_address: &c.deposit_address,
                        asset_id: c.asset_id,
                        up_to: head,
                        sweep_id: None,
                    },
                    self.clock.now(),
                )
                .await?;
            tracing::warn!(
                address = %c.deposit_address,
                network_id = %c.network_id,
                balance = %balance,
                marked,
                "wallet: sweep balance short"
            );
            return Ok(Signed::Skipped);
        }
        let (base_fee, suggested_tip) = self.writer.fees().await?;
        let (tip, max_fee) = fee_caps(base_fee, suggested_tip);
        let plan = match &c.kind {
            NetworkKind::Native => {
                // The estimate is of a small value: the balance less the gas is not known before it.
                let Some(estimate) = self
                    .writer
                    .estimate_gas(&c.deposit_address, &Address(hot).to_hex(), 1, &[])
                    .await?
                else {
                    return Ok(Signed::Skipped);
                };
                let gas = gas_limit(estimate).ok_or_else(|| {
                    AppError::internal("gas estimate of the sweep beyond the cap")
                })?;
                let Some(value) = native_sweep_value(balance, gas, max_fee) else {
                    return Ok(Signed::Skipped);
                };
                Plan {
                    kind: SweepKind::Sweep,
                    candidate: c,
                    asset_id: c.asset_id,
                    key: KeyRef::Deposit(index),
                    from: c.deposit_address.clone(),
                    to: hot,
                    call: TxCall {
                        to: hot,
                        value,
                        data: Vec::new(),
                    },
                    value,
                    gas,
                    tip,
                    max_fee,
                    head,
                    audit_amount: display(value, c.scale, c.decimals, &c.asset_code),
                }
            }
            NetworkKind::Erc20 { contract } => {
                let Some(coin) = gas_asset else {
                    tracing::warn!(
                        chain_id,
                        network_id = %c.network_id,
                        "wallet: sweep has no gas asset; the chain has no native network to pay gas"
                    );
                    return Ok(Signed::Skipped);
                };
                let contract_bytes = address_bytes(contract)
                    .ok_or_else(|| AppError::internal("bad token contract"))?;
                let call = withdrawal_call(&c.kind, hot, Some(contract_bytes), balance)
                    .ok_or_else(|| AppError::internal("token network without a contract"))?;
                let Some(estimate) = self
                    .writer
                    .estimate_gas(&c.deposit_address, contract, 0, &call.data)
                    .await?
                else {
                    tracing::warn!(chain_id, network_id = %c.network_id, "wallet: token sweep reverts on estimate");
                    return Ok(Signed::Skipped);
                };
                let gas = gas_limit(estimate).ok_or_else(|| {
                    AppError::internal("gas estimate of the sweep beyond the cap")
                })?;
                let coin_held = self.writer.native_balance(&c.deposit_address).await?;
                match token_gas(coin_held, gas, base_fee, tip, max_fee) {
                    Ok(cap) => Plan {
                        kind: SweepKind::Sweep,
                        candidate: c,
                        asset_id: c.asset_id,
                        key: KeyRef::Deposit(index),
                        from: c.deposit_address.clone(),
                        to: hot,
                        call,
                        value: balance,
                        gas,
                        tip: tip.min(cap),
                        max_fee: cap,
                        head,
                        audit_amount: display(balance, c.scale, c.decimals, &c.asset_code),
                    },
                    Err(top_up) => {
                        let deposit = address_bytes(&c.deposit_address)
                            .ok_or_else(|| AppError::internal("bad deposit address"))?;
                        let Some(estimate) = self
                            .writer
                            .estimate_gas(&Address(hot).to_hex(), &c.deposit_address, top_up, &[])
                            .await?
                        else {
                            return Ok(Signed::Skipped);
                        };
                        let top_up_gas = gas_limit(estimate).ok_or_else(|| {
                            AppError::internal("gas estimate of the top-up beyond the cap")
                        })?;
                        Plan {
                            kind: SweepKind::GasTopUp,
                            candidate: c,
                            asset_id: coin.asset_id,
                            key: KeyRef::Hot,
                            from: Address(hot).to_hex(),
                            to: deposit,
                            call: TxCall {
                                to: deposit,
                                value: top_up,
                                data: Vec::new(),
                            },
                            value: top_up,
                            gas: top_up_gas,
                            tip,
                            max_fee,
                            head,
                            audit_amount: display(
                                top_up,
                                coin.scale,
                                coin.decimals,
                                &coin.asset_code,
                            ),
                        }
                    }
                }
            }
        };
        self.sign_sweep(chain_id, plan).await
    }

    /// Signs one transaction of the plan under the sending address's allocator lock and stores it
    /// before anything is sent (WAL-25).
    async fn sign_sweep(&self, chain_id: i64, p: Plan<'_>) -> Result<Signed, AppError> {
        let c = p.candidate;
        let pending = self.writer.pending_nonce(&p.from).await?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let stored = self
            .send_store
            .lock_nonce(tx.conn(), chain_id, &p.from, pending, now)
            .await?;
        if self
            .sweep_store
            .open_for_address(tx.conn(), chain_id, &c.deposit_address)
            .await?
        {
            tx.rollback().await?;
            return Ok(Signed::Skipped);
        }
        let nonce = next_nonce(Some(stored), pending);
        let id = ids::new();
        let purpose = match p.kind {
            SweepKind::Sweep => SignPurpose::Sweep,
            SweepKind::GasTopUp => SignPurpose::GasTopUp,
        };
        let request = SignRequest {
            key: p.key,
            tx: Eip1559Tx {
                chain_id: u64::try_from(chain_id).map_err(AppError::internal)?,
                nonce,
                max_priority_fee_per_gas: p.tip,
                max_fee_per_gas: p.max_fee,
                gas_limit: p.gas,
                to: Address(p.call.to),
                value: p.call.value,
                data: p.call.data,
            },
            audit: SignAudit {
                purpose,
                reference: id.to_string(),
                amount: p.audit_amount,
                destination: Address(p.to),
                approved_by: None,
            },
        };
        let signed = match self.signer.sign(&request).await {
            Ok(signed) => signed,
            Err(e) => {
                tx.rollback().await?;
                return Err(AppError::internal(e));
            }
        };
        if signed.from.to_hex() != p.from {
            return Err(AppError::internal(
                "the signer signed with another key than the sending address",
            ));
        }
        let row = Sweep {
            id,
            kind: p.kind,
            status: SweepStatus::Signed,
            chain_id,
            network_id: c.network_id,
            asset_id: p.asset_id,
            deposit_index: c.deposit_index,
            deposit_address: c.deposit_address.clone(),
            from_address: p.from.clone(),
            to_address: Address(p.to).to_hex(),
            value: p.value,
            balance_block: p.head,
            nonce,
            gas_limit: p.gas,
            max_fee_per_gas: p.max_fee,
            tx_hash: signed.hash_hex(),
            signed_tx: signed.raw_hex(),
            broadcast_at: None,
            broadcast_attempts: 0,
            mined_block: None,
            created_at: now,
        };
        self.sweep_store.insert_sweep(tx.conn(), &row).await?;
        self.send_store
            .set_nonce(tx.conn(), chain_id, &p.from, nonce + 1, now)
            .await?;
        tx.commit().await?;
        Ok(match p.kind {
            SweepKind::Sweep => Signed::Sweep(id),
            SweepKind::GasTopUp => Signed::TopUp(id),
        })
    }

    /// Sends the stored bytes of an open transaction; whether the node took them. A nonce the
    /// chain gave to another transaction fails it (no coin moved, no gas paid): the next pass
    /// signs anew with the allocator's next nonce.
    async fn broadcast_sweep(&self, id: Uuid) -> Result<bool, AppError> {
        let s = self
            .sweep_store
            .sweep(self.db.conn(), id)
            .await?
            .ok_or_else(|| AppError::internal("sweep not found"))?;
        let outcome = match self.writer.send_raw(&s.signed_tx).await? {
            SendOutcome::NonceTooLow(msg) => match self.writer.receipt(&s.tx_hash).await? {
                Some(_) => SendOutcome::Sent,
                None => SendOutcome::NonceTooLow(msg),
            },
            other => other,
        };
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let Some(current) = self.sweep_store.lock_sweep(tx.conn(), id).await? else {
            return Ok(false);
        };
        if !matches!(current.status, SweepStatus::Signed | SweepStatus::Broadcast) {
            tx.rollback().await?;
            return Ok(false);
        }
        let error = match &outcome {
            SendOutcome::Sent => None,
            SendOutcome::NonceTooLow(m) => Some(clip(&format!("nonce too low: {m}"))),
            SendOutcome::Refused(m) => Some(clip(m)),
        };
        self.sweep_store
            .record_sweep_send(tx.conn(), id, now, error.as_deref())
            .await?;
        if let SendOutcome::NonceTooLow(_) = outcome {
            self.sweep_store
                .close_sweep(tx.conn(), id, SweepStatus::Failed, None, None, now)
                .await?;
            tracing::error!(
                sweep_id = %id,
                nonce = s.nonce,
                from = %s.from_address,
                alert = "wallet_sweep_nonce_used",
                "sweep nonce used by another transaction: the sweep failed and is signed anew"
            );
        }
        tx.commit().await?;
        if let Some(e) = error {
            tracing::warn!(sweep_id = %id, error = %e, "wallet: sweep broadcast refused");
        }
        Ok(outcome == SendOutcome::Sent)
    }

    /// Follows a `broadcast` transaction: send it again while not mined, close it once final.
    async fn track_sweep(&self, id: Uuid) -> Result<Tracked, AppError> {
        let s = self
            .sweep_store
            .sweep(self.db.conn(), id)
            .await?
            .ok_or_else(|| AppError::internal("sweep not found"))?;
        let Some(receipt) = self.writer.receipt(&s.tx_hash).await? else {
            if rebroadcast_due(s.broadcast_at, self.clock.now()) {
                self.broadcast_sweep(id).await?;
            }
            return Ok(Tracked::Waiting);
        };
        if s.mined_block != Some(receipt.block_number) {
            self.sweep_store
                .set_sweep_mined(self.db.conn(), id, receipt.block_number)
                .await?;
        }
        let registry = self.registry().await?;
        let net = registry
            .send_network(s.network_id)?
            .ok_or_else(|| AppError::internal("sweep network not found"))?;
        let head = self.writer.head().await?;
        if !is_final(head, receipt.block_number, net.confirmations) {
            return Ok(Tracked::Waiting);
        }
        let coin = registry
            .gas_asset(s.chain_id)?
            .ok_or_else(|| AppError::internal("the chain has no native network to post gas"))?;
        let paid = gas_paid(
            receipt.gas_used,
            receipt.effective_gas_price,
            s.max_fee_per_gas,
        );
        let gas = ledger_amount(paid, coin.scale, coin.decimals)
            .ok_or_else(|| AppError::internal("gas paid out of range"))?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let Some(current) = self.sweep_store.lock_sweep(tx.conn(), id).await? else {
            return Ok(Tracked::Waiting);
        };
        if current.status != SweepStatus::Broadcast {
            tx.rollback().await?;
            return Ok(Tracked::Waiting);
        }
        let entry = if gas.minor() > 0 {
            Some(
                self.funds
                    .post_gas(
                        &mut tx,
                        &ChainGas {
                            reference: format!("sweep:{id}"),
                            asset_id: coin.asset_id,
                            asset_code: coin.asset_code.clone(),
                            amount: gas,
                        },
                    )
                    .await?,
            )
        } else {
            None
        };
        let status = if receipt.success {
            SweepStatus::Confirmed
        } else {
            SweepStatus::Failed
        };
        if status == SweepStatus::Confirmed && s.kind == SweepKind::Sweep {
            self.sweep_store
                .mark_swept(
                    tx.conn(),
                    &SweepMark {
                        chain_id: s.chain_id,
                        deposit_address: &s.deposit_address,
                        asset_id: s.asset_id,
                        up_to: s.balance_block,
                        sweep_id: Some(id),
                    },
                    now,
                )
                .await?;
        }
        self.sweep_store
            .close_sweep(tx.conn(), id, status, Some(paid), entry, now)
            .await?;
        tx.commit().await?;
        if status == SweepStatus::Failed {
            tracing::error!(sweep_id = %id, tx_hash = %s.tx_hash, "wallet: sweep reverted");
            return Ok(Tracked::Failed);
        }
        Ok(Tracked::Confirmed)
    }

    /// Compares the hot wallet's balance of each limited network with its `hot_wallet_max`
    /// (WAL-34); how many alerts were raised.
    async fn check_hot_limits(&self, chain_id: i64, hot: &str) -> Result<u32, AppError> {
        let limits = self.registry().await?.hot_limits(chain_id)?;
        let mut raised = 0;
        for l in limits {
            let balance = match &l.kind {
                NetworkKind::Native => self.writer.native_balance(hot).await?,
                NetworkKind::Erc20 { contract } => self.writer.token_balance(contract, hot).await?,
            };
            let held = ledger_amount(balance, l.scale, l.decimals)
                .ok_or_else(|| AppError::internal("hot wallet balance out of range"))?;
            let now = self.clock.now();
            let mut tx = self.db.begin().await?;
            if over_hot_limit(held, l.hot_wallet_max) {
                if self
                    .sweep_store
                    .raise_hot_alert(tx.conn(), &l, chain_id, held, now)
                    .await?
                {
                    self.publish_hot_wallet_over_limit(
                        &mut tx,
                        &HotWalletOverLimit {
                            network_id: l.network_id,
                            asset_id: l.asset_id,
                            chain_id,
                        },
                    )
                    .await?;
                    raised += 1;
                    tracing::error!(
                        chain_id,
                        network_id = %l.network_id,
                        asset = %l.asset_code,
                        balance = %held,
                        max = %l.hot_wallet_max,
                        alert = "wallet_hot_wallet_over_limit",
                        "hot wallet above its limit: move the excess to cold storage (WAL-23)"
                    );
                }
            } else {
                self.sweep_store
                    .clear_hot_alert(tx.conn(), l.network_id)
                    .await?;
            }
            tx.commit().await?;
        }
        Ok(raised)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: a native sweep keeps its gas, an ERC-20 sweep waits for its confirmed top-up, gas is posted once, one open transaction per address, one hot limit alert per excursion"]
    fn sweep_path_rules() {}
}
