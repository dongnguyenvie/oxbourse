//! The deposit address tables (WAL-10) on [`PgStore`]: `wallet_deposit_addresses`, its index
//! sequence, and the asset registry's networks (WAL-2).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

use super::{PgStore, amount, decode, small};
use crate::app::DepositRepository;
use crate::domain::{DepositAsset, DepositNetwork, MemberDepositAddress};

#[derive(sqlx::FromRow)]
struct AssetRow {
    id: Uuid,
    code: String,
    scale: i16,
    enabled: bool,
}

#[derive(sqlx::FromRow)]
struct NetworkRow {
    chain_id: i64,
    kind: String,
    contract_address: Option<String>,
    decimals: i16,
    min_deposit: String,
    confirmations: i32,
    deposit_enabled: bool,
}

impl TryFrom<NetworkRow> for DepositNetwork {
    type Error = DbError;
    fn try_from(r: NetworkRow) -> Result<Self, DbError> {
        Ok(Self {
            chain_id: r.chain_id,
            kind: r.kind,
            contract_address: r.contract_address,
            decimals: small(r.decimals)?,
            min_deposit: amount(&r.min_deposit)?,
            confirmations: r.confirmations,
            deposit_enabled: r.deposit_enabled,
        })
    }
}

#[derive(sqlx::FromRow)]
struct AddressRow {
    user_id: Uuid,
    derivation_index: i64,
    address: String,
    created_at: DateTime<Utc>,
}

impl TryFrom<AddressRow> for MemberDepositAddress {
    type Error = DbError;
    fn try_from(r: AddressRow) -> Result<Self, DbError> {
        Ok(Self {
            user_id: r.user_id,
            index: u32::try_from(r.derivation_index).map_err(|_| decode("bad deposit index"))?,
            address: r.address,
            created_at: r.created_at,
        })
    }
}

#[async_trait]
impl DepositRepository for PgStore {
    async fn deposit_asset(
        &self,
        conn: Conn<'_>,
        asset_code: &str,
    ) -> Result<Option<DepositAsset>, DbError> {
        let mut c = conn.acquire().await?;
        let asset: Option<AssetRow> =
            sqlx::query_as("SELECT id, code, scale, enabled FROM assets WHERE code = $1")
                .bind(asset_code)
                .fetch_optional(&mut *c)
                .await
                .map_err(DbError::from_sqlx)?;
        let Some(asset) = asset else {
            return Ok(None);
        };
        let rows: Vec<NetworkRow> = sqlx::query_as(
            "SELECT chain_id, kind, contract_address, decimals, min_deposit::text AS min_deposit, \
             confirmations, deposit_enabled FROM asset_networks WHERE asset_id = $1 \
             ORDER BY chain_id",
        )
        .bind(asset.id)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(Some(DepositAsset {
            asset_id: asset.id,
            code: asset.code,
            scale: small(asset.scale)?,
            enabled: asset.enabled,
            networks: rows
                .into_iter()
                .map(DepositNetwork::try_from)
                .collect::<Result<_, _>>()?,
        }))
    }

    async fn member_deposit_address(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
    ) -> Result<Option<MemberDepositAddress>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<AddressRow> = sqlx::query_as(
            "SELECT user_id, derivation_index, address, created_at \
             FROM wallet_deposit_addresses WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(MemberDepositAddress::try_from).transpose()
    }

    async fn next_deposit_index(&self, conn: Conn<'_>) -> Result<u32, DbError> {
        let mut c = conn.acquire().await?;
        let (index,): (i64,) = sqlx::query_as("SELECT nextval('wallet_deposit_index_seq')")
            .fetch_one(&mut *c)
            .await
            .map_err(DbError::from_sqlx)?;
        u32::try_from(index).map_err(|_| decode("deposit index out of range"))
    }

    async fn insert_deposit_address(
        &self,
        conn: Conn<'_>,
        row: &MemberDepositAddress,
    ) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let done = sqlx::query(
            "INSERT INTO wallet_deposit_addresses (user_id, derivation_index, address, created_at) \
             VALUES ($1, $2, $3, $4) ON CONFLICT (user_id) DO NOTHING",
        )
        .bind(row.user_id)
        .bind(i64::from(row.index))
        .bind(&row.address)
        .bind(row.created_at)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }
}
