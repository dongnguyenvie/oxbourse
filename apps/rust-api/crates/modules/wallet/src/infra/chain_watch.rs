//! The chain watcher's tables (WAL-11, WAL-12, WAL-13) on [`PgStore`]: `wallet_deposits`,
//! `wallet_chain_cursors`, `wallet_chain_blocks`, and the registry networks and deposit addresses
//! it reads. Block numbers are `bigint` (heights stay far below 2^63).

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

use super::{PgStore, amount, decode, small};
use crate::app::ChainWatchStore;
use crate::domain::{
    ChainBlock, DEFAULT_CONFIRMATIONS, Deposit, WatchNetwork, deposit_status_label,
    parse_deposit_status,
};

fn height(n: u64) -> Result<i64, DbError> {
    i64::try_from(n).map_err(|_| decode("block number out of range"))
}

fn unheight(n: i64) -> Result<u64, DbError> {
    u64::try_from(n).map_err(|_| decode("negative block number"))
}

#[derive(sqlx::FromRow)]
struct BlockRow {
    number: i64,
    hash: String,
    parent_hash: String,
}

#[derive(sqlx::FromRow)]
struct NetworkRow {
    asset_id: Uuid,
    code: String,
    scale: i16,
    decimals: i16,
    token: Option<String>,
    min_deposit: String,
    confirmations: i32,
    watched: bool,
}

#[derive(sqlx::FromRow)]
struct DepositRow {
    id: Uuid,
    idempotency_key: String,
    user_id: Uuid,
    asset_id: Uuid,
    chain_id: i64,
    token_address: Option<String>,
    from_address: String,
    to_address: String,
    tx_hash: String,
    log_index: Option<i64>,
    block_number: i64,
    block_hash: String,
    chain_amount: String,
    amount: String,
    status: String,
    ledger_entry_id: Option<Uuid>,
    seen_at: DateTime<Utc>,
}

impl TryFrom<DepositRow> for Deposit {
    type Error = DbError;
    fn try_from(r: DepositRow) -> Result<Self, DbError> {
        Ok(Self {
            id: r.id,
            idempotency_key: r.idempotency_key,
            user_id: r.user_id,
            asset_id: r.asset_id,
            chain_id: r.chain_id,
            token_address: r.token_address,
            from_address: r.from_address,
            to_address: r.to_address,
            tx_hash: r.tx_hash,
            log_index: r.log_index.map(unheight).transpose()?,
            block_number: unheight(r.block_number)?,
            block_hash: r.block_hash,
            chain_amount: r
                .chain_amount
                .parse()
                .map_err(|_| decode("bad chain amount"))?,
            amount: amount(&r.amount)?,
            status: parse_deposit_status(&r.status).ok_or_else(|| decode("bad deposit status"))?,
            ledger_entry_id: r.ledger_entry_id,
            seen_at: r.seen_at,
        })
    }
}

const DEPOSIT_COLUMNS: &str = "id, idempotency_key, user_id, asset_id, chain_id, token_address, \
     from_address, to_address, tx_hash, log_index, block_number, block_hash, \
     chain_amount::text AS chain_amount, amount::text AS amount, status::text AS status, \
     ledger_entry_id, seen_at";

#[async_trait]
impl ChainWatchStore for PgStore {
    async fn ensure_cursor(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        start: u64,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO wallet_chain_cursors (chain_id, next_block, updated_at) VALUES ($1, $2, $3) \
             ON CONFLICT (chain_id) DO NOTHING",
        )
        .bind(chain_id)
        .bind(height(start)?)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn lock_cursor(&self, conn: Conn<'_>, chain_id: i64) -> Result<Option<u64>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT next_block FROM wallet_chain_cursors WHERE chain_id = $1 \
             FOR UPDATE SKIP LOCKED",
        )
        .bind(chain_id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(|(n,)| unheight(n)).transpose()
    }

    async fn set_cursor(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        next: u64,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_chain_cursors SET next_block = $2, updated_at = $3 WHERE chain_id = $1",
        )
        .bind(chain_id)
        .bind(height(next)?)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn window(&self, conn: Conn<'_>, chain_id: i64) -> Result<Vec<ChainBlock>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<BlockRow> = sqlx::query_as(
            "SELECT number, hash, parent_hash FROM wallet_chain_blocks WHERE chain_id = $1 \
             ORDER BY number DESC",
        )
        .bind(chain_id)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter()
            .map(|r| {
                Ok(ChainBlock {
                    number: unheight(r.number)?,
                    hash: r.hash,
                    parent_hash: r.parent_hash,
                })
            })
            .collect()
    }

    async fn put_blocks(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        blocks: &[ChainBlock],
        floor: u64,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        let numbers = blocks
            .iter()
            .map(|b| height(b.number))
            .collect::<Result<Vec<_>, _>>()?;
        let hashes: Vec<&str> = blocks.iter().map(|b| b.hash.as_str()).collect();
        let parents: Vec<&str> = blocks.iter().map(|b| b.parent_hash.as_str()).collect();
        sqlx::query(
            "INSERT INTO wallet_chain_blocks (chain_id, number, hash, parent_hash) \
             SELECT $1, * FROM UNNEST($2::bigint[], $3::text[], $4::text[]) \
             ON CONFLICT (chain_id, number) DO UPDATE \
             SET hash = EXCLUDED.hash, parent_hash = EXCLUDED.parent_hash",
        )
        .bind(chain_id)
        .bind(&numbers)
        .bind(&hashes)
        .bind(&parents)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        sqlx::query("DELETE FROM wallet_chain_blocks WHERE chain_id = $1 AND number < $2")
            .bind(chain_id)
            .bind(height(floor)?)
            .execute(&mut *c)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn delete_blocks_above(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        number: u64,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query("DELETE FROM wallet_chain_blocks WHERE chain_id = $1 AND number > $2")
            .bind(chain_id)
            .bind(height(number)?)
            .execute(&mut *c)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn networks(&self, conn: Conn<'_>, chain_id: i64) -> Result<Vec<WatchNetwork>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<NetworkRow> = sqlx::query_as(
            "SELECT a.id AS asset_id, a.code, a.scale, n.decimals, \
             lower(n.contract_address) AS token, n.min_deposit::text AS min_deposit, \
             n.confirmations, (a.enabled AND n.deposit_enabled) AS watched \
             FROM asset_networks n JOIN assets a ON a.id = n.asset_id WHERE n.chain_id = $1",
        )
        .bind(chain_id)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter()
            .map(|r| {
                Ok(WatchNetwork {
                    asset_id: r.asset_id,
                    asset_code: r.code,
                    scale: small(r.scale)?,
                    decimals: small(r.decimals)?,
                    token: r.token,
                    min_deposit: amount(&r.min_deposit)?,
                    confirmations: u64::try_from(r.confirmations)
                        .ok()
                        .filter(|c| *c > 0)
                        .unwrap_or(DEFAULT_CONFIRMATIONS),
                    watched: r.watched,
                })
            })
            .collect()
    }

    async fn owners(
        &self,
        conn: Conn<'_>,
        addresses: &[String],
    ) -> Result<HashMap<String, Uuid>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<(String, Uuid)> = sqlx::query_as(
            "SELECT lower(address), user_id FROM wallet_deposit_addresses \
             WHERE lower(address) = ANY($1)",
        )
        .bind(addresses)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().collect())
    }

    async fn record_deposit(&self, conn: Conn<'_>, d: &Deposit) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO wallet_deposits (id, idempotency_key, user_id, asset_id, chain_id, \
             token_address, from_address, to_address, tx_hash, log_index, block_number, block_hash, \
             chain_amount, amount, status, seen_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13::numeric, $14::numeric, \
             $15::wallet_deposit_status, $16, $16) \
             ON CONFLICT (idempotency_key) DO UPDATE SET block_number = EXCLUDED.block_number, \
             block_hash = EXCLUDED.block_hash, chain_amount = EXCLUDED.chain_amount, \
             amount = EXCLUDED.amount, status = EXCLUDED.status, updated_at = EXCLUDED.updated_at \
             WHERE wallet_deposits.status = 'dropped'",
        )
        .bind(d.id)
        .bind(&d.idempotency_key)
        .bind(d.user_id)
        .bind(d.asset_id)
        .bind(d.chain_id)
        .bind(&d.token_address)
        .bind(&d.from_address)
        .bind(&d.to_address)
        .bind(&d.tx_hash)
        .bind(d.log_index.map(height).transpose()?)
        .bind(height(d.block_number)?)
        .bind(&d.block_hash)
        .bind(d.chain_amount.to_string())
        .bind(d.amount.minor().to_string())
        .bind(deposit_status_label(d.status))
        .bind(d.seen_at)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn drop_deposits_above(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        number: u64,
        now: DateTime<Utc>,
    ) -> Result<u64, DbError> {
        let mut c = conn.acquire().await?;
        let done = sqlx::query(
            "UPDATE wallet_deposits SET status = 'dropped', updated_at = $3 \
             WHERE chain_id = $1 AND block_number > $2 AND status IN ('seen', 'below_minimum')",
        )
        .bind(chain_id)
        .bind(height(number)?)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected())
    }

    async fn flag_reorged_above(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        number: u64,
        now: DateTime<Utc>,
    ) -> Result<Vec<Deposit>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<DepositRow> = sqlx::query_as(&format!(
            "UPDATE wallet_deposits SET reorged_at = $3, updated_at = $3 \
             WHERE chain_id = $1 AND block_number > $2 AND status = 'credited' \
             AND reorged_at IS NULL RETURNING {DEPOSIT_COLUMNS}"
        ))
        .bind(chain_id)
        .bind(height(number)?)
        .bind(now)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter().map(Deposit::try_from).collect()
    }

    async fn seen_deposits(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        max_block: u64,
    ) -> Result<Vec<Deposit>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<DepositRow> = sqlx::query_as(&format!(
            "SELECT {DEPOSIT_COLUMNS} FROM wallet_deposits \
             WHERE chain_id = $1 AND status = 'seen' AND block_number <= $2 \
             ORDER BY block_number, id"
        ))
        .bind(chain_id)
        .bind(height(max_block)?)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter().map(Deposit::try_from).collect()
    }

    async fn mark_credited(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        entry_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_deposits SET status = 'credited', ledger_entry_id = $2, \
             credited_at = $3, updated_at = $3 WHERE id = $1 AND status = 'seen'",
        )
        .bind(id)
        .bind(entry_id)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn last_credited_at(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        asset_id: Uuid,
    ) -> Result<Option<DateTime<Utc>>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<(Option<DateTime<Utc>>,)> = sqlx::query_as(
            "SELECT max(credited_at) FROM wallet_deposits \
             WHERE user_id = $1 AND asset_id = $2 AND status = 'credited'",
        )
        .bind(user_id)
        .bind(asset_id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.and_then(|(at,)| at))
    }
}
