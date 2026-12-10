//! The signing path of a withdrawal (WAL-22, WAL-25, WAL-32): job `wallet.withdrawal-send`. Each
//! pass takes the open withdrawals of the configured chain, oldest first, one at a time:
//!
//! 1. **Sign** an `approved` one: in one transaction that locks the withdrawal and the hot
//!    wallet's nonce row (`wallet_nonces`, the serialised allocator), build the EIP-1559
//!    transaction (native value, or an ERC-20 `transfer`), sign it through the [`Signer`]
//!    (audited, WAL-32), store the signed bytes, hash and nonce, move the withdrawal to `signing`
//!    and the allocator to the next nonce. Nothing is sent before this commits.
//! 2. **Broadcast** a `signing` one: send the stored bytes; sent, or already known to the node,
//!    it becomes `broadcast`. Any other refusal is recorded and the next pass sends the same bytes
//!    again; a nonce the chain already used by another transaction waits for staff (a replacement
//!    is a staff action, WAL-25).
//! 3. **Track** a `broadcast` one: no receipt yet → the same bytes are sent again after
//!    [`REBROADCAST_AFTER`](crate::domain::REBROADCAST_AFTER); mined with the network's
//!    confirmations → `confirmed` with its hold captured (amount and fee leave the member, LED-11),
//!    or `failed` with the hold released when it reverted (WAL-21, WAL-26); either way the gas it
//!    paid is posted (`withdrawal:<id>:gas`, WAL-22). Any transaction of the withdrawal may be the
//!    one mined: a staff replacement keeps the hashes it superseded (WAL-25).
//!
//! Signing never happens twice for one withdrawal: the status moves under the row lock, and a
//! retry only ever sends the stored transaction (WAL-25); only `adminReplaceWithdrawal` re-signs.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_audit::AuditEvent;
use oxb_infra_queue::{JobError, JobResult};
use oxb_infra_signer::{
    Address, Eip1559Tx, KeyRef, SignAudit, SignPurpose, SignRequest, SignerError,
};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::WithdrawalStatus;
use oxb_kernel_db::{Conn, DbError};
use oxb_kernel_money::{Scale, to_display};
use serde_json::json;
use uuid::Uuid;

use super::admin_approve_withdrawal::{AUDIT_ENTITY, audit_state};
use super::{ChainGas, UseCases};
use crate::domain::{
    ERROR_MAX, NetworkKind, SEND_BATCH, SendNetwork, SignedWithdrawal, Withdrawal, address_bytes,
    can_move, fee_caps, gas_limit, gas_paid, is_final, ledger_amount, next_nonce, rebroadcast_due,
    withdrawal_call,
};

/// The audit action of a signed withdrawal (WAL-32).
pub(crate) const AUDIT_SIGN: &str = "wallet.withdrawal.sign";

/// A mined transaction as the signing path reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxReceipt {
    pub block_number: u64,
    /// Receipt status 1; a reverted transaction moved nothing.
    pub success: bool,
    /// Gas the transaction used (a reverted one too).
    pub gas_used: u64,
    /// The wei per gas it paid; `None` when the node does not report it.
    pub effective_gas_price: Option<u128>,
}

/// How the node took a raw transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendOutcome {
    /// Accepted, or already held (in its pool or mined): the transaction is out.
    Sent,
    /// The nonce is already used on chain.
    NonceTooLow(String),
    /// Refused for another reason (fee, connection); the same bytes go again next pass.
    Refused(String),
}

/// What the signing path asks of the node (WAL-22), adapted in `infra` over `oxb_infra_chain`.
/// Addresses and hashes are lowercase `0x` hex.
#[async_trait]
pub trait ChainWriter: Send + Sync {
    /// The verified chain id; `None` when no node is configured (the path is off).
    async fn chain_id(&self) -> Result<Option<u64>, AppError>;
    /// Height of the chain head.
    async fn head(&self) -> Result<u64, AppError>;
    /// The next nonce of `address` counting the node's pool.
    async fn pending_nonce(&self, address: &str) -> Result<u64, AppError>;
    /// The head's base fee and the suggested tip, wei per gas.
    async fn fees(&self) -> Result<(u128, u128), AppError>;
    /// The gas a call would use; `None` when the call reverts.
    async fn estimate_gas(
        &self,
        from: &str,
        to: &str,
        value: u128,
        data: &[u8],
    ) -> Result<Option<u64>, AppError>;
    /// Sends signed bytes (`0x` hex).
    async fn send_raw(&self, raw: &str) -> Result<SendOutcome, AppError>;
    /// The receipt of a mined transaction; `None` while it is not mined.
    async fn receipt(&self, tx_hash: &str) -> Result<Option<TxReceipt>, AppError>;
    /// The coin balance of `address` at the head, wei (sweeps, WAL-33).
    async fn native_balance(&self, address: &str) -> Result<u128, AppError>;
    /// The ERC-20 balance of `holder` at the head of the token at `contract`, base units.
    async fn token_balance(&self, contract: &str, holder: &str) -> Result<u128, AppError>;
}

/// The signing path's tables: `wallet_nonces` and the chain fields of `wallet_withdrawals`.
#[async_trait]
pub trait SendStore: Send + Sync {
    /// Up to `limit` withdrawals of `chain_id` in `approved`, `signing` or `broadcast`, oldest
    /// first, with their status.
    async fn open_withdrawals(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        limit: i64,
    ) -> Result<Vec<(Uuid, WithdrawalStatus)>, DbError>;
    /// Locks the allocator row of a sending address (`FOR UPDATE`) and returns its next nonce;
    /// the row is created with `start` when missing.
    async fn lock_nonce(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        address: &str,
        start: u64,
        now: DateTime<Utc>,
    ) -> Result<u64, DbError>;
    /// Moves the allocator of a sending address to `next`.
    async fn set_nonce(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        address: &str,
        next: u64,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// The chain fields of a signed withdrawal; `None` before it is signed.
    async fn signed(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<SignedWithdrawal>, DbError>;
    /// Stores the signed transaction of a withdrawal (WAL-25).
    async fn store_signed(&self, conn: Conn<'_>, s: &SignedWithdrawal) -> Result<(), DbError>;
    /// Records a send: its time, one more attempt and the node's refusal (`None` when it was
    /// taken).
    async fn record_send(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        now: DateTime<Utc>,
        error: Option<&str>,
    ) -> Result<(), DbError>;
    /// Records the block a transaction was mined in.
    async fn set_mined(&self, conn: Conn<'_>, id: Uuid, block: u64) -> Result<(), DbError>;
    /// Records the gas a mined transaction of the withdrawal paid (wei) and the entry that posted
    /// it (none when it paid nothing); `mined_hash` becomes the withdrawal's hash, the current one
    /// joining the replaced ones when they differ (WAL-22, WAL-25).
    async fn set_gas(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        mined_hash: &str,
        gas_fee: u128,
        gas_entry_id: Option<Uuid>,
    ) -> Result<(), DbError>;
    /// Records the confirmation and the entry that captured the hold.
    async fn set_confirmed(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        capture_entry_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
}

/// The capture of a confirmed withdrawal's hold (LED-11): `amount` leaves through
/// `hot_wallet:<asset>`, `fee` goes to the `fees` system account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithdrawalCapture {
    pub withdrawal_id: Uuid,
    pub hold_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub amount: oxb_kernel_money::Amount,
    pub fee: oxb_kernel_money::Amount,
}

/// The gas a mined transaction of a withdrawal paid (WAL-22): its hash, the wei and the ledger
/// amount of the chain's coin to post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MinedGas {
    pub hash: String,
    pub paid: u128,
    pub gas: ChainGas,
}

/// A signer refusal that no retry changes: the withdrawal fails.
pub(crate) fn permanent(e: &SignerError) -> bool {
    matches!(
        e,
        SignerError::ChainId(_) | SignerError::KeyRef(_) | SignerError::RefusedInProduction(_)
    )
}

fn clip(s: &str) -> String {
    s.chars().take(ERROR_MAX).collect()
}

impl UseCases {
    /// One pass of `wallet.withdrawal-send` (module doc). A withdrawal that fails its step is
    /// logged and left for the next pass; the others go on.
    pub async fn run_withdrawal_send(&self) -> JobResult {
        let Some(chain_id) = self
            .writer
            .chain_id()
            .await
            .map_err(|e| JobError::retry(e.to_string()))?
        else {
            return Ok(());
        };
        let chain_id = i64::try_from(chain_id).map_err(|e| JobError::permanent(e.to_string()))?;
        let open = self
            .send_store
            .open_withdrawals(self.db.conn(), chain_id, SEND_BATCH)
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let (mut signed, mut sent, mut confirmed, mut failed, mut errors) = (0, 0, 0, 0, 0);
        for (id, status) in open {
            let step = match status {
                WithdrawalStatus::Approved => match self.sign_withdrawal(id, chain_id).await {
                    Ok(Signed::Yes) => {
                        signed += 1;
                        self.broadcast_withdrawal(id)
                            .await
                            .map(|s| sent += u32::from(s))
                    }
                    Ok(Signed::Failed) => {
                        failed += 1;
                        Ok(())
                    }
                    Ok(Signed::Skipped) => Ok(()),
                    Err(e) => Err(e),
                },
                WithdrawalStatus::Signing => self
                    .broadcast_withdrawal(id)
                    .await
                    .map(|s| sent += u32::from(s)),
                WithdrawalStatus::Broadcast => match self.track_withdrawal(id).await {
                    Ok(Tracked::Confirmed) => {
                        confirmed += 1;
                        Ok(())
                    }
                    Ok(Tracked::Failed) => {
                        failed += 1;
                        Ok(())
                    }
                    Ok(Tracked::Waiting) => Ok(()),
                    Err(e) => Err(e),
                },
                _ => Ok(()),
            };
            if let Err(e) = step {
                errors += 1;
                tracing::error!(withdrawal_id = %id, error = %e, "wallet: withdrawal send step failed");
            }
        }
        tracing::info!(
            chain_id,
            signed,
            sent,
            confirmed,
            failed,
            errors,
            "wallet: withdrawal send ok"
        );
        Ok(())
    }

    /// Signs an `approved` withdrawal with the hot wallet's next nonce and stores the signed
    /// transaction before anything is sent (WAL-22, WAL-25). The signer call runs while the
    /// allocator row is locked: one nonce, one transaction.
    async fn sign_withdrawal(&self, id: Uuid, chain_id: i64) -> Result<Signed, AppError> {
        let hot = self
            .signer
            .address(KeyRef::Hot)
            .await
            .map_err(AppError::internal)?;
        let from = hot.to_hex();
        let pending = self.writer.pending_nonce(&from).await?;
        let (base_fee, tip) = self.writer.fees().await?;

        let mut tx = self.db.begin().await?;
        let Some(mut w) = self.repo.lock_withdrawal(tx.conn(), id).await? else {
            return Ok(Signed::Skipped);
        };
        if w.status != WithdrawalStatus::Approved || w.chain_id != chain_id {
            tx.rollback().await?;
            return Ok(Signed::Skipped);
        }
        let net = self
            .registry()
            .await?
            .send_network(w.network_id)?
            .ok_or_else(|| AppError::internal("withdrawal network not found"))?;
        let call = build_call(&w, &net)?;
        let estimate = self
            .writer
            .estimate_gas(&from, &Address(call.to).to_hex(), call.value, &call.data)
            .await?;
        // A call that reverts would burn the hot wallet's gas and fail on chain: it fails here,
        // its hold released (WAL-21).
        let Some(estimate) = estimate else {
            tx.rollback().await?;
            self.fail_withdrawal(id, "the transfer reverts (gas estimate refused)")
                .await?;
            return Ok(Signed::Failed);
        };
        let gas = gas_limit(estimate)
            .ok_or_else(|| AppError::internal("gas estimate of the withdrawal beyond the cap"))?;
        let now = self.clock.now();
        let stored = self
            .send_store
            .lock_nonce(tx.conn(), chain_id, &from, pending, now)
            .await?;
        let nonce = next_nonce(Some(stored), pending);
        let (max_priority_fee_per_gas, max_fee_per_gas) = fee_caps(base_fee, tip);
        let request = SignRequest {
            key: KeyRef::Hot,
            tx: Eip1559Tx {
                chain_id: u64::try_from(chain_id).map_err(AppError::internal)?,
                nonce,
                max_priority_fee_per_gas,
                max_fee_per_gas,
                gas_limit: gas,
                to: Address(call.to),
                value: call.value,
                data: call.data,
            },
            audit: SignAudit {
                purpose: SignPurpose::Withdrawal,
                reference: w.id.to_string(),
                amount: display_amount(&w),
                destination: Address(
                    address_bytes(&w.address)
                        .ok_or_else(|| AppError::internal("bad withdrawal address"))?,
                ),
                approved_by: w.approved_by.clone(),
            },
        };
        let signed = match self.signer.sign(&request).await {
            Ok(signed) => signed,
            Err(e) if permanent(&e) => {
                tx.rollback().await?;
                self.fail_withdrawal(id, &format!("signing refused: {e}"))
                    .await?;
                return Ok(Signed::Failed);
            }
            Err(e) => return Err(AppError::internal(e)),
        };
        if signed.from != hot {
            return Err(AppError::internal(
                "the signer signed with another key than the hot wallet",
            ));
        }
        let before = w.clone();
        let record = SignedWithdrawal {
            id,
            chain_id,
            from_address: from.clone(),
            nonce,
            tx_hash: signed.hash_hex(),
            signed_tx: signed.raw_hex(),
            signed_at: now,
            broadcast_at: None,
            broadcast_attempts: 0,
            mined_block: None,
            network_id: w.network_id,
            gas_limit: Some(gas),
            max_priority_fee_per_gas: Some(max_priority_fee_per_gas),
            max_fee_per_gas: Some(max_fee_per_gas),
            replaced_tx_hashes: Vec::new(),
        };
        self.send_store.store_signed(tx.conn(), &record).await?;
        self.send_store
            .set_nonce(tx.conn(), chain_id, &from, nonce + 1, now)
            .await?;
        w.status = WithdrawalStatus::Signing;
        w.tx_hash = Some(record.tx_hash.clone());
        w.updated_at = now;
        self.repo.update_withdrawal(tx.conn(), &w).await?;
        self.audit
            .write(&mut tx, sign_audit(&before, &w, &record))
            .await
            .map_err(AppError::internal)?;
        tx.commit().await?;
        Ok(Signed::Yes)
    }

    /// Sends the stored transaction of a `signing` (or a due `broadcast`) withdrawal; whether the
    /// node took it.
    async fn broadcast_withdrawal(&self, id: Uuid) -> Result<bool, AppError> {
        let s = self
            .send_store
            .signed(self.db.conn(), id)
            .await?
            .ok_or_else(|| AppError::internal("signing withdrawal without a signed transaction"))?;
        let outcome = self.writer.send_raw(&s.signed_tx).await?;
        let outcome = match outcome {
            // Ours may be the one that used the nonce: then it is out.
            SendOutcome::NonceTooLow(msg) => match self.mined_receipt(&s).await? {
                Some(_) => SendOutcome::Sent,
                None => {
                    tracing::error!(
                        withdrawal_id = %id,
                        nonce = s.nonce,
                        from = %s.from_address,
                        alert = "wallet_withdrawal_nonce_used",
                        "withdrawal nonce used by another transaction: a staff replacement is needed (WAL-25)"
                    );
                    SendOutcome::NonceTooLow(msg)
                }
            },
            other => other,
        };
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let Some(mut w) = self.repo.lock_withdrawal(tx.conn(), id).await? else {
            return Ok(false);
        };
        let error = match &outcome {
            SendOutcome::Sent => None,
            SendOutcome::NonceTooLow(m) => Some(clip(&format!("nonce too low: {m}"))),
            SendOutcome::Refused(m) => Some(clip(m)),
        };
        self.send_store
            .record_send(tx.conn(), id, now, error.as_deref())
            .await?;
        if error.is_none() && w.status == WithdrawalStatus::Signing {
            w.status = WithdrawalStatus::Broadcast;
            w.updated_at = now;
            self.repo.update_withdrawal(tx.conn(), &w).await?;
        }
        tx.commit().await?;
        if let Some(e) = error {
            tracing::warn!(withdrawal_id = %id, error = %e, "wallet: withdrawal broadcast refused");
        }
        Ok(outcome == SendOutcome::Sent)
    }

    /// The receipt of whichever transaction of the withdrawal mined: the current one, then the
    /// ones a staff replacement superseded (WAL-25); `None` while none is mined.
    pub(crate) async fn mined_receipt(
        &self,
        s: &SignedWithdrawal,
    ) -> Result<Option<(String, TxReceipt)>, AppError> {
        for hash in s.hashes() {
            if let Some(r) = self.writer.receipt(hash).await? {
                return Ok(Some((hash.to_owned(), r)));
            }
        }
        Ok(None)
    }

    /// Follows a `broadcast` withdrawal: rebroadcast while not mined, then confirm or fail once
    /// final, posting the gas it paid either way (WAL-22).
    async fn track_withdrawal(&self, id: Uuid) -> Result<Tracked, AppError> {
        let s = self
            .send_store
            .signed(self.db.conn(), id)
            .await?
            .ok_or_else(|| {
                AppError::internal("broadcast withdrawal without a signed transaction")
            })?;
        let Some((hash, receipt)) = self.mined_receipt(&s).await? else {
            if rebroadcast_due(s.broadcast_at, self.clock.now()) {
                self.broadcast_withdrawal(id).await?;
            }
            return Ok(Tracked::Waiting);
        };
        if s.mined_block != Some(receipt.block_number) {
            self.send_store
                .set_mined(self.db.conn(), id, receipt.block_number)
                .await?;
        }
        let head = self.writer.head().await?;
        let registry = self.registry().await?;
        let net = registry
            .send_network(s.network_id)?
            .ok_or_else(|| AppError::internal("withdrawal network not found"))?;
        if !is_final(head, receipt.block_number, net.confirmations) {
            return Ok(Tracked::Waiting);
        }
        let coin = registry
            .gas_asset(s.chain_id)?
            .ok_or_else(|| AppError::internal("the chain has no native network to post gas"))?;
        let paid = gas_paid(
            receipt.gas_used,
            receipt.effective_gas_price,
            s.max_fee_per_gas.unwrap_or(0),
        );
        let gas = MinedGas {
            hash,
            paid,
            gas: ChainGas {
                reference: format!("withdrawal:{id}"),
                asset_id: coin.asset_id,
                asset_code: coin.asset_code,
                amount: ledger_amount(paid, coin.scale, coin.decimals)
                    .ok_or_else(|| AppError::internal("gas paid out of range"))?,
            },
        };
        if !receipt.success {
            self.close_failed(id, "the transaction reverted on chain", Some(&gas))
                .await?;
            return Ok(Tracked::Failed);
        }
        self.confirm_withdrawal(id, &gas).await?;
        Ok(Tracked::Confirmed)
    }

    /// Posts the gas a mined transaction of the withdrawal paid (a `fee` entry from `fees` to
    /// `hot_wallet:<coin>`, key `withdrawal:<id>:gas`, WAL-22) and records it on the row, in the
    /// caller's transaction.
    pub(crate) async fn post_withdrawal_gas(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        id: Uuid,
        gas: &MinedGas,
    ) -> Result<(), AppError> {
        let entry = if gas.gas.amount.minor() > 0 {
            Some(self.funds.post_gas(tx, &gas.gas).await?)
        } else {
            None
        };
        self.send_store
            .set_gas(tx.conn(), id, &gas.hash, gas.paid, entry)
            .await?;
        Ok(())
    }

    /// Confirms a final, successful withdrawal: its hold is captured (amount through the hot
    /// wallet, fee to `fees`) and its gas posted in the transaction that closes it (WAL-21,
    /// WAL-22, LED-11).
    async fn confirm_withdrawal(&self, id: Uuid, gas: &MinedGas) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let Some(mut w) = self.repo.lock_withdrawal(tx.conn(), id).await? else {
            return Ok(());
        };
        if !can_move(w.status, WithdrawalStatus::Confirmed) {
            tx.rollback().await?;
            return Ok(());
        }
        let entry = self
            .funds
            .capture_withdrawal(
                &mut tx,
                &WithdrawalCapture {
                    withdrawal_id: w.id,
                    hold_id: w.hold_id,
                    asset_id: w.asset_id,
                    asset_code: w.asset_code.clone(),
                    amount: w.amount,
                    fee: w.fee,
                },
            )
            .await?;
        self.post_withdrawal_gas(&mut tx, id, gas).await?;
        let now = self.clock.now();
        w.status = WithdrawalStatus::Confirmed;
        w.closed_at = Some(now);
        w.updated_at = now;
        self.repo.update_withdrawal(tx.conn(), &w).await?;
        self.send_store
            .set_confirmed(tx.conn(), id, entry, now)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// What signing an `approved` withdrawal did.
enum Signed {
    Yes,
    /// The signer refused for good; the withdrawal failed and its hold was released.
    Failed,
    /// Not `approved` any more, or on another chain.
    Skipped,
}

/// What following a `broadcast` withdrawal did.
enum Tracked {
    Confirmed,
    Failed,
    Waiting,
}

/// The call of a withdrawal on its network.
pub(crate) fn build_call(
    w: &Withdrawal,
    net: &SendNetwork,
) -> Result<crate::domain::TxCall, AppError> {
    let beneficiary =
        address_bytes(&w.address).ok_or_else(|| AppError::internal("bad withdrawal address"))?;
    let contract = match &net.kind {
        NetworkKind::Native => None,
        NetworkKind::Erc20 { contract } => {
            Some(address_bytes(contract).ok_or_else(|| AppError::internal("bad token contract"))?)
        }
    };
    let amount = u128::try_from(w.chain_amount).map_err(AppError::internal)?;
    withdrawal_call(&net.kind, beneficiary, contract, amount)
        .ok_or_else(|| AppError::internal("token network without a contract"))
}

/// The amount as the ledger shows it, with the asset (WAL-32 audit).
pub(crate) fn display_amount(w: &Withdrawal) -> String {
    match Scale::new(w.asset_scale) {
        Ok(scale) => format!("{} {}", to_display(w.amount, scale), w.asset_code),
        Err(_) => format!("{} minor {}", w.amount, w.asset_code),
    }
}

/// The audit row of a signed withdrawal (WAL-32): withdrawal id, amount, destination, approval,
/// nonce and hash; never key material.
fn sign_audit(before: &Withdrawal, after: &Withdrawal, s: &SignedWithdrawal) -> AuditEvent {
    let mut state = audit_state(after);
    if let Some(obj) = state.as_object_mut() {
        obj.insert("destination".into(), json!(after.address));
        obj.insert("chainId".into(), json!(s.chain_id));
        obj.insert("from".into(), json!(s.from_address));
        obj.insert("nonce".into(), json!(s.nonce));
        obj.insert("txHash".into(), json!(s.tx_hash));
    }
    AuditEvent {
        actor_id: None,
        action: AUDIT_SIGN.to_owned(),
        entity_type: AUDIT_ENTITY.to_owned(),
        entity_id: Some(after.id.to_string()),
        target_user_id: Some(after.user_id),
        before_state: Some(audit_state(before)),
        after_state: Some(state),
        ..AuditEvent::default()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: sign once under the nonce lock, rebroadcast the stored bytes, confirm captures, revert fails"]
    fn withdrawal_send_rules() {}
}
