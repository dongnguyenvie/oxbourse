use oxb_infra_signer::{Address, Eip1559Tx, KeyRef, SignAudit, SignPurpose, SignRequest};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::WithdrawalStatus;
use serde_json::json;

use super::UseCases;
use super::admin_approve_withdrawal::{Meta, audit_event, withdrawal_id};
use super::withdrawal_send_job::{build_call, display_amount};
use crate::domain::{
    SignedWithdrawal, Withdrawal, address_bytes, fee_caps, gas_limit, replacement_fee,
    withdrawal_not_found, withdrawal_not_pending,
};

/// The audit action of a staff replacement of a stuck withdrawal transaction (WAL-25).
pub(crate) const AUDIT_REPLACE: &str = "wallet.withdrawal.replace";

impl UseCases {
    /// Replaces the transaction of a `signing` or `broadcast` withdrawal none of whose
    /// transactions is mined (WAL-25, XAD-30): the same call, nonce and gas limit, signed again
    /// with tip and fee cap each the higher of the current WAL-22 value and 9/8 of the stored one.
    /// The new bytes and hash are stored (the old hash kept among the replaced ones, any of which
    /// tracking still follows) and the withdrawal goes back to `signing` for the next pass to send.
    /// Audited with the nonce and both hashes.
    pub async fn admin_replace_withdrawal(
        &self,
        admin_id: &str,
        id: &str,
        meta: Meta,
    ) -> Result<Withdrawal, AppError> {
        let id = withdrawal_id(id)?;
        let hot = self
            .signer
            .address(KeyRef::Hot)
            .await
            .map_err(AppError::internal)?;
        let (base_fee, tip) = self.writer.fees().await?;
        let registry = self.registry().await?;

        let mut tx = self.db.begin().await?;
        let before = self
            .repo
            .lock_withdrawal(tx.conn(), id)
            .await?
            .ok_or_else(withdrawal_not_found)?;
        if !matches!(
            before.status,
            WithdrawalStatus::Signing | WithdrawalStatus::Broadcast
        ) {
            return Err(withdrawal_not_pending());
        }
        let s = self
            .send_store
            .signed(tx.conn(), id)
            .await?
            .ok_or_else(|| AppError::internal("signed withdrawal without a transaction"))?;
        // A mined transaction is final or about to be: nothing replaces it.
        if self.mined_receipt(&s).await?.is_some() {
            return Err(withdrawal_not_pending());
        }
        if s.from_address != hot.to_hex() {
            return Err(AppError::internal(
                "the withdrawal was signed by another hot wallet than the signer's",
            ));
        }
        let net = registry
            .send_network(before.network_id)?
            .ok_or_else(|| AppError::internal("withdrawal network not found"))?;
        let call = build_call(&before, &net)?;
        let gas = match s.gas_limit {
            Some(g) => g,
            // A row signed before its gas limit was stored: estimate it again.
            None => {
                let estimate = self
                    .writer
                    .estimate_gas(
                        &s.from_address,
                        &Address(call.to).to_hex(),
                        call.value,
                        &call.data,
                    )
                    .await?
                    .ok_or_else(|| {
                        AppError::internal("the transfer reverts (gas estimate refused)")
                    })?;
                gas_limit(estimate).ok_or_else(|| {
                    AppError::internal("gas estimate of the withdrawal beyond the cap")
                })?
            }
        };
        let (tip_now, cap_now) = fee_caps(base_fee, tip);
        let max_priority_fee_per_gas = replacement_fee(tip_now, s.max_priority_fee_per_gas);
        let max_fee_per_gas =
            replacement_fee(cap_now, s.max_fee_per_gas).max(max_priority_fee_per_gas);
        let request = SignRequest {
            key: KeyRef::Hot,
            tx: Eip1559Tx {
                chain_id: u64::try_from(s.chain_id).map_err(AppError::internal)?,
                nonce: s.nonce,
                max_priority_fee_per_gas,
                max_fee_per_gas,
                gas_limit: gas,
                to: Address(call.to),
                value: call.value,
                data: call.data,
            },
            audit: SignAudit {
                purpose: SignPurpose::Withdrawal,
                reference: before.id.to_string(),
                amount: display_amount(&before),
                destination: Address(
                    address_bytes(&before.address)
                        .ok_or_else(|| AppError::internal("bad withdrawal address"))?,
                ),
                approved_by: before.approved_by.clone(),
            },
        };
        let signed = self
            .signer
            .sign(&request)
            .await
            .map_err(AppError::internal)?;
        if signed.from != hot {
            return Err(AppError::internal(
                "the signer signed with another key than the hot wallet",
            ));
        }
        let now = self.clock.now();
        let mut replaced = s.replaced_tx_hashes.clone();
        replaced.push(s.tx_hash.clone());
        let record = SignedWithdrawal {
            tx_hash: signed.hash_hex(),
            signed_tx: signed.raw_hex(),
            signed_at: now,
            broadcast_at: None,
            broadcast_attempts: 0,
            mined_block: None,
            gas_limit: Some(gas),
            max_priority_fee_per_gas: Some(max_priority_fee_per_gas),
            max_fee_per_gas: Some(max_fee_per_gas),
            replaced_tx_hashes: replaced,
            ..s.clone()
        };
        self.send_store.store_signed(tx.conn(), &record).await?;
        let mut w = before.clone();
        w.status = WithdrawalStatus::Signing;
        w.tx_hash = Some(record.tx_hash.clone());
        w.updated_at = now;
        self.repo.update_withdrawal(tx.conn(), &w).await?;
        let mut event = audit_event(AUDIT_REPLACE, admin_id, &before, &w, meta)?;
        if let Some(obj) = event.after_state.as_mut().and_then(|v| v.as_object_mut()) {
            obj.insert("nonce".into(), json!(s.nonce));
            obj.insert("replacedTxHash".into(), json!(s.tx_hash));
            obj.insert("txHash".into(), json!(record.tx_hash));
            obj.insert("maxFeePerGas".into(), json!(max_fee_per_gas.to_string()));
        }
        self.audit
            .write(&mut tx, event)
            .await
            .map_err(AppError::internal)?;
        tx.commit().await?;
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::replacement_fee;

    #[test]
    fn a_replacement_fee_is_at_least_nine_eighths_of_the_stored_one() {
        assert_eq!(replacement_fee(10, Some(80)), 90);
        assert_eq!(replacement_fee(10, Some(81)), 92);
        assert_eq!(replacement_fee(200, Some(80)), 200);
        assert_eq!(replacement_fee(7, None), 7);
    }
}
