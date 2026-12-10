use std::collections::HashMap;

use async_trait::async_trait;
use oxb_kernel_db::{Conn, DbError};

use crate::app::Repository;
use crate::domain::{Asset, AssetChanges, Network, NetworkChanges, NewAsset, NewNetwork};

/// Postgres implementation of [`Repository`]. Stateless: the connection comes in as a [`Conn`].
pub struct PgStore;

#[derive(sqlx::FromRow)]
struct AssetRow {
    id: String,
    code: String,
    name: String,
    scale: i16,
    enabled: bool,
    withdraw_daily_limit: Option<String>,
    withdraw_review_threshold: Option<String>,
    withdraw_dual_threshold: Option<String>,
}

#[derive(sqlx::FromRow)]
struct NetworkRow {
    id: String,
    asset_id: String,
    chain_id: i64,
    kind: String,
    contract_address: Option<String>,
    decimals: i16,
    min_deposit: String,
    min_withdraw: String,
    max_withdraw: Option<String>,
    withdraw_fee: String,
    confirmations: i32,
    deposit_enabled: bool,
    withdraw_enabled: bool,
    sweep_min: Option<String>,
    hot_wallet_max: Option<String>,
}

/// Loads the assets (all, or the one with `only` as id) with their networks.
async fn load(conn: Conn<'_>, only: Option<&str>) -> Result<Vec<Asset>, DbError> {
    {
        let mut guard = conn.acquire().await?;
        let assets: Vec<AssetRow> = sqlx::query_as(
            "SELECT id::text AS id, code, name, scale, enabled, \
             withdraw_daily_limit::text AS withdraw_daily_limit, \
             withdraw_review_threshold::text AS withdraw_review_threshold, \
             withdraw_dual_threshold::text AS withdraw_dual_threshold FROM assets              WHERE ($1::uuid IS NULL OR id = $1::uuid) ORDER BY assets.code",
        )
        .bind(only)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        let networks: Vec<NetworkRow> = sqlx::query_as(
            "SELECT id::text AS id, asset_id::text AS asset_id, chain_id, kind, contract_address, \
             decimals, min_deposit::text AS min_deposit, min_withdraw::text AS min_withdraw, \
             max_withdraw::text AS max_withdraw, withdraw_fee::text AS withdraw_fee, confirmations, \
             deposit_enabled, withdraw_enabled, sweep_min::text AS sweep_min, \
             hot_wallet_max::text AS hot_wallet_max FROM asset_networks              WHERE ($1::uuid IS NULL OR asset_id = $1::uuid)              ORDER BY asset_networks.chain_id, asset_networks.id",
        )
        .bind(only)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;

        let mut by_asset: HashMap<String, Vec<Network>> = HashMap::new();
        for n in networks {
            by_asset.entry(n.asset_id).or_default().push(Network {
                id: n.id,
                chain_id: n.chain_id,
                kind: n.kind,
                contract_address: n.contract_address,
                decimals: n.decimals,
                min_deposit: n.min_deposit,
                min_withdraw: n.min_withdraw,
                max_withdraw: n.max_withdraw,
                withdraw_fee: n.withdraw_fee,
                confirmations: n.confirmations,
                deposit_enabled: n.deposit_enabled,
                withdraw_enabled: n.withdraw_enabled,
                sweep_min: n.sweep_min,
                hot_wallet_max: n.hot_wallet_max,
            });
        }
        Ok(assets
            .into_iter()
            .map(|a| Asset {
                networks: by_asset.remove(&a.id).unwrap_or_default(),
                id: a.id,
                code: a.code,
                name: a.name,
                scale: a.scale,
                enabled: a.enabled,
                withdraw_daily_limit: a.withdraw_daily_limit,
                withdraw_review_threshold: a.withdraw_review_threshold,
                withdraw_dual_threshold: a.withdraw_dual_threshold,
            })
            .collect())
    }
}

#[async_trait]
impl Repository for PgStore {
    async fn list_assets(&self, conn: Conn<'_>) -> Result<Vec<Asset>, DbError> {
        load(conn, None).await
    }

    async fn find_asset(&self, conn: Conn<'_>, id: &str) -> Result<Option<Asset>, DbError> {
        Ok(load(conn, Some(id)).await?.into_iter().next())
    }

    async fn insert_asset(
        &self,
        conn: Conn<'_>,
        id: &str,
        asset: &NewAsset,
    ) -> Result<(), DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO assets (id, code, name, scale, enabled, updated_at)              VALUES ($1::uuid, $2, $3, $4, true, now())",
        )
        .bind(id)
        .bind(&asset.code)
        .bind(&asset.name)
        .bind(asset.scale)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn update_asset(
        &self,
        conn: Conn<'_>,
        id: &str,
        changes: &AssetChanges,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let done = sqlx::query(
            "UPDATE assets SET name = COALESCE($2, name), enabled = COALESCE($3, enabled),              updated_at = now() WHERE id = $1::uuid",
        )
        .bind(id)
        .bind(changes.name.as_deref())
        .bind(changes.enabled)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn insert_network(
        &self,
        conn: Conn<'_>,
        id: &str,
        asset_id: &str,
        n: &NewNetwork,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let done = sqlx::query(
            "INSERT INTO asset_networks (id, asset_id, chain_id, kind, contract_address, decimals,              min_deposit, min_withdraw, max_withdraw, withdraw_fee, confirmations,              deposit_enabled, withdraw_enabled, updated_at)              SELECT $1::uuid, a.id, $3, $4, $5, $6, $7::numeric, $8::numeric, $9::numeric,              $10::numeric, $11, false, false, now() FROM assets a WHERE a.id = $2::uuid",
        )
        .bind(id)
        .bind(asset_id)
        .bind(n.chain_id)
        .bind(&n.kind)
        .bind(n.contract_address.as_deref())
        .bind(n.decimals)
        .bind(&n.min_deposit)
        .bind(&n.min_withdraw)
        .bind(n.max_withdraw.as_deref())
        .bind(&n.withdraw_fee)
        .bind(n.confirmations)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn update_network(
        &self,
        conn: Conn<'_>,
        asset_id: &str,
        id: &str,
        c: &NetworkChanges,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let (set_max, max) = match &c.max_withdraw {
            Some(v) => (true, v.as_deref()),
            None => (false, None),
        };
        let done = sqlx::query(
            "UPDATE asset_networks SET              min_deposit = COALESCE($3::numeric, min_deposit),              min_withdraw = COALESCE($4::numeric, min_withdraw),              max_withdraw = CASE WHEN $5 THEN $6::numeric ELSE max_withdraw END,              withdraw_fee = COALESCE($7::numeric, withdraw_fee),              confirmations = COALESCE($8, confirmations),              deposit_enabled = COALESCE($9, deposit_enabled),              withdraw_enabled = COALESCE($10, withdraw_enabled),              updated_at = now() WHERE id = $1::uuid AND asset_id = $2::uuid",
        )
        .bind(id)
        .bind(asset_id)
        .bind(c.min_deposit.as_deref())
        .bind(c.min_withdraw.as_deref())
        .bind(set_max)
        .bind(max)
        .bind(c.withdraw_fee.as_deref())
        .bind(c.confirmations)
        .bind(c.deposit_enabled)
        .bind(c.withdraw_enabled)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }
}
