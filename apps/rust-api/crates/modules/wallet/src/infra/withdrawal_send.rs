//! The signing path's adapters (WAL-22, WAL-25): [`ChainWriter`] over `oxb_infra_chain` (the same
//! client as the watcher) and [`SendStore`] over `wallet_nonces` and the chain fields of
//! `wallet_withdrawals`.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_chain::{Address, Hash};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::WithdrawalStatus;
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

use super::chain_reader::chain_err;
use super::{EvmChain, PgStore, decode};
use crate::app::{ChainWriter, SendOutcome, SendStore, TxReceipt};
use crate::domain::{SignedWithdrawal, parse_status};

fn hex_bytes(s: &str) -> Result<Vec<u8>, AppError> {
    let body = s
        .strip_prefix("0x")
        .ok_or_else(|| AppError::internal("signed transaction is not 0x hex"))?;
    if !body.len().is_multiple_of(2) {
        return Err(AppError::internal("signed transaction has an odd length"));
    }
    body.as_bytes()
        .chunks(2)
        .map(|p| {
            std::str::from_utf8(p)
                .ok()
                .and_then(|d| u8::from_str_radix(d, 16).ok())
                .ok_or_else(|| AppError::internal("signed transaction is not hex"))
        })
        .collect()
}

#[async_trait]
impl ChainWriter for EvmChain {
    async fn chain_id(&self) -> Result<Option<u64>, AppError> {
        self.verified_chain_id().await
    }

    async fn head(&self) -> Result<u64, AppError> {
        self.client().await?.block_number().await.map_err(chain_err)
    }

    async fn pending_nonce(&self, address: &str) -> Result<u64, AppError> {
        let address = Address::parse(address).map_err(chain_err)?;
        self.client()
            .await?
            .transaction_count(&address, true)
            .await
            .map_err(chain_err)
    }

    async fn fees(&self) -> Result<(u128, u128), AppError> {
        let q = self.client().await?.fees().await.map_err(chain_err)?;
        Ok((q.base_fee_per_gas, q.max_priority_fee_per_gas))
    }

    async fn estimate_gas(
        &self,
        from: &str,
        to: &str,
        value: u128,
        data: &[u8],
    ) -> Result<Option<u64>, AppError> {
        let from = Address::parse(from).map_err(chain_err)?;
        let to = Address::parse(to).map_err(chain_err)?;
        match self
            .client()
            .await?
            .estimate_gas(&from, &to, value, data)
            .await
        {
            Ok(gas) => Ok(Some(gas)),
            Err(e) if e.is_execution_reverted() => Ok(None),
            Err(e) => Err(chain_err(e)),
        }
    }

    async fn send_raw(&self, raw: &str) -> Result<SendOutcome, AppError> {
        let bytes = hex_bytes(raw)?;
        match self.client().await?.send_raw_transaction(&bytes).await {
            Ok(_) => Ok(SendOutcome::Sent),
            Err(e) if e.is_known_transaction() => Ok(SendOutcome::Sent),
            Err(e) if e.is_nonce_too_low() => Ok(SendOutcome::NonceTooLow(e.to_string())),
            Err(e) => Ok(SendOutcome::Refused(e.to_string())),
        }
    }

    async fn receipt(&self, tx_hash: &str) -> Result<Option<TxReceipt>, AppError> {
        let hash = Hash::parse(tx_hash).map_err(chain_err)?;
        Ok(self
            .client()
            .await?
            .receipt(&hash)
            .await
            .map_err(chain_err)?
            .map(|r| TxReceipt {
                block_number: r.block_number,
                success: r.success,
                gas_used: r.gas_used,
                effective_gas_price: r.effective_gas_price,
            }))
    }

    async fn native_balance(&self, address: &str) -> Result<u128, AppError> {
        let address = Address::parse(address).map_err(chain_err)?;
        self.client()
            .await?
            .native_balance(&address)
            .await
            .map_err(chain_err)
    }

    async fn token_balance(&self, contract: &str, holder: &str) -> Result<u128, AppError> {
        let token = Address::parse(contract).map_err(chain_err)?;
        let holder = Address::parse(holder).map_err(chain_err)?;
        self.client()
            .await?
            .erc20_balance(&token, &holder)
            .await
            .map_err(chain_err)
    }
}

fn nonce_of(v: i64) -> Result<u64, DbError> {
    u64::try_from(v).map_err(|_| decode("negative nonce"))
}

fn db_nonce(v: u64) -> Result<i64, DbError> {
    i64::try_from(v).map_err(|_| decode("nonce out of range"))
}

#[derive(sqlx::FromRow)]
struct SignedRow {
    id: Uuid,
    chain_id: i64,
    from_address: String,
    nonce: i64,
    tx_hash: String,
    signed_tx: String,
    signed_at: DateTime<Utc>,
    broadcast_at: Option<DateTime<Utc>>,
    broadcast_attempts: i32,
    mined_block: Option<i64>,
    network_id: Uuid,
    gas_limit: Option<i64>,
    max_priority_fee_per_gas: Option<String>,
    max_fee_per_gas: Option<String>,
    replaced_tx_hashes: Vec<String>,
}

fn wei(v: Option<String>) -> Result<Option<u128>, DbError> {
    v.map(|v| v.parse().map_err(|_| decode("wei out of range")))
        .transpose()
}

#[async_trait]
impl SendStore for PgStore {
    async fn open_withdrawals(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        limit: i64,
    ) -> Result<Vec<(Uuid, WithdrawalStatus)>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT id, status::text FROM wallet_withdrawals \
             WHERE chain_id = $1 AND status IN ('approved', 'signing', 'broadcast') \
             ORDER BY id ASC LIMIT $2",
        )
        .bind(chain_id)
        .bind(limit)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter()
            .map(|(id, s)| {
                parse_status(&s)
                    .map(|s| (id, s))
                    .ok_or_else(|| decode("bad withdrawal status"))
            })
            .collect()
    }

    async fn lock_nonce(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        address: &str,
        start: u64,
        now: DateTime<Utc>,
    ) -> Result<u64, DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO wallet_nonces (chain_id, address, next_nonce, updated_at) \
             VALUES ($1, lower($2), $3, $4) ON CONFLICT (chain_id, address) DO NOTHING",
        )
        .bind(chain_id)
        .bind(address)
        .bind(db_nonce(start)?)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        let (next,): (i64,) = sqlx::query_as(
            "SELECT next_nonce FROM wallet_nonces WHERE chain_id = $1 AND address = lower($2) \
             FOR UPDATE",
        )
        .bind(chain_id)
        .bind(address)
        .fetch_one(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        nonce_of(next)
    }

    async fn set_nonce(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        address: &str,
        next: u64,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_nonces SET next_nonce = $3, updated_at = $4 \
             WHERE chain_id = $1 AND address = lower($2)",
        )
        .bind(chain_id)
        .bind(address)
        .bind(db_nonce(next)?)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn signed(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<SignedWithdrawal>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<SignedRow> = sqlx::query_as(
            "SELECT id, chain_id, from_address, nonce, tx_hash, signed_tx, signed_at, \
             broadcast_at, broadcast_attempts, mined_block, network_id, gas_limit, \
             max_priority_fee_per_gas::text AS max_priority_fee_per_gas, \
             max_fee_per_gas::text AS max_fee_per_gas, replaced_tx_hashes FROM wallet_withdrawals \
             WHERE id = $1 AND tx_hash IS NOT NULL",
        )
        .bind(id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(|r| {
            Ok(SignedWithdrawal {
                id: r.id,
                chain_id: r.chain_id,
                from_address: r.from_address,
                nonce: nonce_of(r.nonce)?,
                tx_hash: r.tx_hash,
                signed_tx: r.signed_tx,
                signed_at: r.signed_at,
                broadcast_at: r.broadcast_at,
                broadcast_attempts: r.broadcast_attempts,
                mined_block: r
                    .mined_block
                    .map(|b| u64::try_from(b).map_err(|_| decode("negative block")))
                    .transpose()?,
                network_id: r.network_id,
                gas_limit: r
                    .gas_limit
                    .map(|g| u64::try_from(g).map_err(|_| decode("negative gas")))
                    .transpose()?,
                max_priority_fee_per_gas: wei(r.max_priority_fee_per_gas)?,
                max_fee_per_gas: wei(r.max_fee_per_gas)?,
                replaced_tx_hashes: r.replaced_tx_hashes,
            })
        })
        .transpose()
    }

    async fn store_signed(&self, conn: Conn<'_>, s: &SignedWithdrawal) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_withdrawals SET from_address = lower($2), nonce = $3, tx_hash = $4, \
             signed_tx = $5, signed_at = $6, gas_limit = $7, \
             max_priority_fee_per_gas = $8::numeric, max_fee_per_gas = $9::numeric, \
             replaced_tx_hashes = $10, broadcast_at = $11, broadcast_attempts = $12, \
             last_broadcast_error = NULL, mined_block = NULL WHERE id = $1",
        )
        .bind(s.id)
        .bind(&s.from_address)
        .bind(db_nonce(s.nonce)?)
        .bind(&s.tx_hash)
        .bind(&s.signed_tx)
        .bind(s.signed_at)
        .bind(
            s.gas_limit
                .map(|g| i64::try_from(g).map_err(|_| decode("gas out of range")))
                .transpose()?,
        )
        .bind(s.max_priority_fee_per_gas.map(|v| v.to_string()))
        .bind(s.max_fee_per_gas.map(|v| v.to_string()))
        .bind(&s.replaced_tx_hashes)
        .bind(s.broadcast_at)
        .bind(s.broadcast_attempts)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn record_send(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        now: DateTime<Utc>,
        error: Option<&str>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_withdrawals SET broadcast_attempts = broadcast_attempts + 1, \
             last_broadcast_error = $3, \
             broadcast_at = CASE WHEN $3::text IS NULL THEN $2 ELSE broadcast_at END \
             WHERE id = $1",
        )
        .bind(id)
        .bind(now)
        .bind(error)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn set_mined(&self, conn: Conn<'_>, id: Uuid, block: u64) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query("UPDATE wallet_withdrawals SET mined_block = $2 WHERE id = $1")
            .bind(id)
            .bind(i64::try_from(block).map_err(|_| decode("block out of range"))?)
            .execute(&mut *c)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn set_confirmed(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        capture_entry_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_withdrawals SET capture_entry_id = $2, confirmed_at = $3 WHERE id = $1",
        )
        .bind(id)
        .bind(capture_entry_id)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn set_gas(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        mined_hash: &str,
        gas_fee: u128,
        gas_entry_id: Option<Uuid>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        // A replaced transaction that mined becomes the withdrawal's hash; the current one joins
        // the replaced ones (WAL-25).
        sqlx::query(
            "UPDATE wallet_withdrawals SET gas_fee = $3::numeric, gas_entry_id = $4, \
             replaced_tx_hashes = CASE WHEN tx_hash = $2 THEN replaced_tx_hashes \
               ELSE array_append(array_remove(replaced_tx_hashes, $2), tx_hash) END, \
             tx_hash = $2 WHERE id = $1",
        )
        .bind(id)
        .bind(mined_hash)
        .bind(gas_fee.to_string())
        .bind(gas_entry_id)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }
}
