//! [`SweepStore`] over `wallet_sweeps`, the sweep marks of `wallet_deposits`, the thresholds of
//! `asset_networks` and `wallet_hot_wallet_alerts` (WAL-33, WAL-34). Amounts cross the wire as
//! text; addresses are compared lowercase.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::{PgStore, amount, decode, small};
use crate::app::{SweepMark, SweepStore};
use crate::domain::{
    GasAsset, HotLimit, NetworkKind, Sweep, SweepCandidate, SweepStatus, parse_sweep_kind,
    parse_sweep_status, sweep_kind_label, sweep_status_label,
};

const SWEEP_COLUMNS: &str = "id, kind::text AS kind, status::text AS status, chain_id, network_id, \
     asset_id, deposit_index, deposit_address, from_address, to_address, value::text AS value, \
     balance_block, nonce, gas_limit, max_fee_per_gas::text AS max_fee_per_gas, tx_hash, \
     signed_tx, broadcast_at, broadcast_attempts, mined_block, created_at";

fn unsigned(v: i64, what: &str) -> Result<u64, DbError> {
    u64::try_from(v).map_err(|_| decode(what))
}

fn signed(v: u64, what: &str) -> Result<i64, DbError> {
    i64::try_from(v).map_err(|_| decode(what))
}

fn wei(text: &str) -> Result<u128, DbError> {
    text.parse::<u128>()
        .map_err(|_| decode(&format!("bad base-unit amount {text}")))
}

fn network_kind(kind: &str, contract: Option<String>) -> Result<NetworkKind, DbError> {
    match (kind, contract) {
        ("native", _) => Ok(NetworkKind::Native),
        ("erc20", Some(contract)) => Ok(NetworkKind::Erc20 {
            contract: contract.to_lowercase(),
        }),
        _ => Err(decode("bad network kind")),
    }
}

#[derive(sqlx::FromRow)]
struct SweepRow {
    id: Uuid,
    kind: String,
    status: String,
    chain_id: i64,
    network_id: Uuid,
    asset_id: Uuid,
    deposit_index: i64,
    deposit_address: String,
    from_address: String,
    to_address: String,
    value: String,
    balance_block: i64,
    nonce: i64,
    gas_limit: i64,
    max_fee_per_gas: String,
    tx_hash: String,
    signed_tx: String,
    broadcast_at: Option<DateTime<Utc>>,
    broadcast_attempts: i32,
    mined_block: Option<i64>,
    created_at: DateTime<Utc>,
}

impl TryFrom<SweepRow> for Sweep {
    type Error = DbError;
    fn try_from(r: SweepRow) -> Result<Self, DbError> {
        Ok(Self {
            id: r.id,
            kind: parse_sweep_kind(&r.kind).ok_or_else(|| decode("bad sweep kind"))?,
            status: parse_sweep_status(&r.status).ok_or_else(|| decode("bad sweep status"))?,
            chain_id: r.chain_id,
            network_id: r.network_id,
            asset_id: r.asset_id,
            deposit_index: u32::try_from(r.deposit_index)
                .map_err(|_| decode("deposit index out of range"))?,
            deposit_address: r.deposit_address,
            from_address: r.from_address,
            to_address: r.to_address,
            value: wei(&r.value)?,
            balance_block: unsigned(r.balance_block, "negative block")?,
            nonce: unsigned(r.nonce, "negative nonce")?,
            gas_limit: unsigned(r.gas_limit, "negative gas")?,
            max_fee_per_gas: wei(&r.max_fee_per_gas)?,
            tx_hash: r.tx_hash,
            signed_tx: r.signed_tx,
            broadcast_at: r.broadcast_at,
            broadcast_attempts: r.broadcast_attempts,
            mined_block: r
                .mined_block
                .map(|b| unsigned(b, "negative block"))
                .transpose()?,
            created_at: r.created_at,
        })
    }
}

#[derive(sqlx::FromRow)]
struct CandidateRow {
    network_id: Uuid,
    asset_id: Uuid,
    asset_code: String,
    scale: i16,
    decimals: i16,
    kind: String,
    contract_address: Option<String>,
    sweep_min: String,
    derivation_index: i64,
    deposit_address: String,
}

#[derive(sqlx::FromRow)]
struct CoinRow {
    network_id: Uuid,
    asset_id: Uuid,
    asset_code: String,
    scale: i16,
    decimals: i16,
}

#[derive(sqlx::FromRow)]
struct LimitRow {
    network_id: Uuid,
    asset_id: Uuid,
    asset_code: String,
    scale: i16,
    decimals: i16,
    kind: String,
    contract_address: Option<String>,
    hot_wallet_max: String,
}

#[async_trait]
impl SweepStore for PgStore {
    async fn open_sweeps(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        limit: i64,
    ) -> Result<Vec<Sweep>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<SweepRow> = sqlx::query_as(&format!(
            "SELECT {SWEEP_COLUMNS} FROM wallet_sweeps \
             WHERE chain_id = $1 AND status IN ('signed', 'broadcast') ORDER BY id ASC LIMIT $2"
        ))
        .bind(chain_id)
        .bind(limit)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter().map(Sweep::try_from).collect()
    }

    async fn lock_sweep(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<Sweep>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<SweepRow> = sqlx::query_as(&format!(
            "SELECT {SWEEP_COLUMNS} FROM wallet_sweeps WHERE id = $1 FOR UPDATE"
        ))
        .bind(id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(Sweep::try_from).transpose()
    }

    async fn open_for_address(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        deposit_address: &str,
    ) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let (open,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM wallet_sweeps WHERE chain_id = $1 \
             AND deposit_address = lower($2) AND status IN ('signed', 'broadcast'))",
        )
        .bind(chain_id)
        .bind(deposit_address)
        .fetch_one(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(open)
    }

    async fn insert_sweep(&self, conn: Conn<'_>, s: &Sweep) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO wallet_sweeps (id, kind, status, chain_id, network_id, asset_id, \
             deposit_index, deposit_address, from_address, to_address, value, balance_block, \
             nonce, gas_limit, max_fee_per_gas, tx_hash, signed_tx, created_at, updated_at) \
             VALUES ($1, $2::wallet_sweep_kind, $3::wallet_sweep_status, $4, $5, $6, $7, \
             lower($8), lower($9), lower($10), $11::numeric, $12, $13, $14, $15::numeric, $16, \
             $17, $18, $18)",
        )
        .bind(s.id)
        .bind(sweep_kind_label(s.kind))
        .bind(sweep_status_label(s.status))
        .bind(s.chain_id)
        .bind(s.network_id)
        .bind(s.asset_id)
        .bind(i64::from(s.deposit_index))
        .bind(&s.deposit_address)
        .bind(&s.from_address)
        .bind(&s.to_address)
        .bind(s.value.to_string())
        .bind(signed(s.balance_block, "block out of range")?)
        .bind(signed(s.nonce, "nonce out of range")?)
        .bind(signed(s.gas_limit, "gas out of range")?)
        .bind(s.max_fee_per_gas.to_string())
        .bind(&s.tx_hash)
        .bind(&s.signed_tx)
        .bind(s.created_at)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn record_sweep_send(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        now: DateTime<Utc>,
        error: Option<&str>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_sweeps SET broadcast_attempts = broadcast_attempts + 1, \
             last_broadcast_error = $3, \
             broadcast_at = CASE WHEN $3::text IS NULL THEN $2 ELSE broadcast_at END, \
             status = CASE WHEN $3::text IS NULL AND status = 'signed' \
                 THEN 'broadcast'::wallet_sweep_status ELSE status END, \
             updated_at = $2 WHERE id = $1",
        )
        .bind(id)
        .bind(now)
        .bind(error)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn set_sweep_mined(&self, conn: Conn<'_>, id: Uuid, block: u64) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query("UPDATE wallet_sweeps SET mined_block = $2 WHERE id = $1")
            .bind(id)
            .bind(signed(block, "block out of range")?)
            .execute(&mut *c)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn close_sweep(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        status: SweepStatus,
        gas_fee: Option<u128>,
        gas_entry_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_sweeps SET status = $2::wallet_sweep_status, gas_fee = $3::numeric, \
             gas_entry_id = $4, closed_at = $5, updated_at = $5 WHERE id = $1",
        )
        .bind(id)
        .bind(sweep_status_label(status))
        .bind(gas_fee.map(|g| g.to_string()))
        .bind(gas_entry_id)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn mark_swept(
        &self,
        conn: Conn<'_>,
        mark: &SweepMark<'_>,
        now: DateTime<Utc>,
    ) -> Result<u64, DbError> {
        let mut c = conn.acquire().await?;
        let done = sqlx::query(
            "UPDATE wallet_deposits SET sweep_id = $5, swept_at = $6, updated_at = $6 \
             WHERE chain_id = $1 AND lower(to_address) = lower($2) AND asset_id = $3 \
             AND block_number <= $4 AND swept_at IS NULL AND status IN ('seen', 'credited')",
        )
        .bind(mark.chain_id)
        .bind(mark.deposit_address)
        .bind(mark.asset_id)
        .bind(signed(mark.up_to, "block out of range")?)
        .bind(mark.sweep_id)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected())
    }

    async fn sweep_candidates(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        limit: i64,
    ) -> Result<Vec<SweepCandidate>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<CandidateRow> = sqlx::query_as(
            "SELECT n.id AS network_id, n.asset_id, a.code AS asset_code, a.scale, n.decimals, \
                    n.kind, n.contract_address, n.sweep_min::text AS sweep_min, \
                    da.derivation_index, lower(da.address) AS deposit_address \
             FROM wallet_deposits d \
             JOIN wallet_deposit_addresses da ON lower(da.address) = lower(d.to_address) \
             JOIN asset_networks n ON n.asset_id = d.asset_id AND n.chain_id = d.chain_id \
                  AND lower(coalesce(n.contract_address, '')) = lower(coalesce(d.token_address, '')) \
             JOIN assets a ON a.id = n.asset_id \
             WHERE d.chain_id = $1 AND d.status = 'credited' AND d.swept_at IS NULL \
               AND n.sweep_min IS NOT NULL \
               AND NOT EXISTS (SELECT 1 FROM wallet_sweeps s WHERE s.chain_id = d.chain_id \
                   AND s.deposit_address = lower(d.to_address) \
                   AND s.status IN ('signed', 'broadcast')) \
             GROUP BY n.id, n.asset_id, a.code, a.scale, n.decimals, n.kind, n.contract_address, \
                      n.sweep_min, da.derivation_index, da.address \
             HAVING sum(d.amount) >= n.sweep_min \
             ORDER BY min(d.credited_at) ASC LIMIT $2",
        )
        .bind(chain_id)
        .bind(limit)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter()
            .map(|r| {
                Ok(SweepCandidate {
                    network_id: r.network_id,
                    asset_id: r.asset_id,
                    asset_code: r.asset_code,
                    scale: small(r.scale)?,
                    decimals: small(r.decimals)?,
                    kind: network_kind(&r.kind, r.contract_address)?,
                    sweep_min: amount(&r.sweep_min)?,
                    deposit_index: u32::try_from(r.derivation_index)
                        .map_err(|_| decode("deposit index out of range"))?,
                    deposit_address: r.deposit_address,
                })
            })
            .collect()
    }

    async fn gas_asset(&self, conn: Conn<'_>, chain_id: i64) -> Result<Option<GasAsset>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<CoinRow> = sqlx::query_as(
            "SELECT n.id AS network_id, n.asset_id, a.code AS asset_code, a.scale, n.decimals \
             FROM asset_networks n JOIN assets a ON a.id = n.asset_id \
             WHERE n.chain_id = $1 AND n.kind = 'native' ORDER BY n.id LIMIT 1",
        )
        .bind(chain_id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(|r| {
            Ok(GasAsset {
                network_id: r.network_id,
                asset_id: r.asset_id,
                asset_code: r.asset_code,
                scale: small(r.scale)?,
                decimals: small(r.decimals)?,
            })
        })
        .transpose()
    }

    async fn hot_limits(&self, conn: Conn<'_>, chain_id: i64) -> Result<Vec<HotLimit>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<LimitRow> = sqlx::query_as(
            "SELECT n.id AS network_id, n.asset_id, a.code AS asset_code, a.scale, n.decimals, \
                    n.kind, n.contract_address, n.hot_wallet_max::text AS hot_wallet_max \
             FROM asset_networks n JOIN assets a ON a.id = n.asset_id \
             WHERE n.chain_id = $1 AND n.hot_wallet_max IS NOT NULL ORDER BY n.id",
        )
        .bind(chain_id)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter()
            .map(|r| {
                Ok(HotLimit {
                    network_id: r.network_id,
                    asset_id: r.asset_id,
                    asset_code: r.asset_code,
                    scale: small(r.scale)?,
                    decimals: small(r.decimals)?,
                    kind: network_kind(&r.kind, r.contract_address)?,
                    hot_wallet_max: amount(&r.hot_wallet_max)?,
                })
            })
            .collect()
    }

    async fn raise_hot_alert(
        &self,
        conn: Conn<'_>,
        limit: &HotLimit,
        chain_id: i64,
        balance: Amount,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let done = sqlx::query(
            "INSERT INTO wallet_hot_wallet_alerts \
             (network_id, chain_id, balance, hot_wallet_max, raised_at) \
             VALUES ($1, $2, $3::numeric, $4::numeric, $5) ON CONFLICT (network_id) DO NOTHING",
        )
        .bind(limit.network_id)
        .bind(chain_id)
        .bind(balance.to_string())
        .bind(limit.hot_wallet_max.to_string())
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn clear_hot_alert(&self, conn: Conn<'_>, network_id: Uuid) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let done = sqlx::query("DELETE FROM wallet_hot_wallet_alerts WHERE network_id = $1")
            .bind(network_id)
            .execute(&mut *c)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }
}
