use std::collections::HashMap;

use async_trait::async_trait;
use oxb_kernel_db::{Conn, DbError};

use crate::app::Repository;
use crate::domain::{Asset, Network};

/// Postgres implementation of [`Repository`]. Stateless: the connection comes in as a [`Conn`].
pub struct PgStore;

#[derive(sqlx::FromRow)]
struct AssetRow {
    id: String,
    code: String,
    name: String,
    scale: i16,
    enabled: bool,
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
}

#[async_trait]
impl Repository for PgStore {
    async fn list_assets(&self, conn: Conn<'_>) -> Result<Vec<Asset>, DbError> {
        let mut guard = conn.acquire().await?;
        let assets: Vec<AssetRow> = sqlx::query_as(
            "SELECT id::text AS id, code, name, scale, enabled FROM assets ORDER BY assets.code",
        )
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        let networks: Vec<NetworkRow> = sqlx::query_as(
            "SELECT id::text AS id, asset_id::text AS asset_id, chain_id, kind, contract_address, \
             decimals, min_deposit::text AS min_deposit, min_withdraw::text AS min_withdraw, \
             max_withdraw::text AS max_withdraw, withdraw_fee::text AS withdraw_fee, confirmations, \
             deposit_enabled, withdraw_enabled FROM asset_networks ORDER BY asset_networks.chain_id, asset_networks.id",
        )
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
            })
            .collect())
    }
}
