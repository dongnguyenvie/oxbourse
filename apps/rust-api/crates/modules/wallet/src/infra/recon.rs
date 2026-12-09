//! [`ReconStore`] over the asset registry, `wallet_deposits` and `wallet_reconciliation_alerts`
//! (WAL-27, WAL-35). Amounts cross the wire as text.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::{PgStore, amount, small};
use crate::app::{ReconFigures, ReconStore};
use crate::domain::{NetworkKind, ReconNetwork};

#[derive(sqlx::FromRow)]
struct NetworkRow {
    network_id: Uuid,
    asset_id: Uuid,
    asset_code: String,
    scale: i16,
    decimals: i16,
    kind: String,
    contract_address: Option<String>,
}

#[async_trait]
impl ReconStore for PgStore {
    async fn recon_networks(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
    ) -> Result<Vec<ReconNetwork>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<NetworkRow> = sqlx::query_as(
            "SELECT n.id AS network_id, n.asset_id, a.code AS asset_code, a.scale, n.decimals, \
                    n.kind, n.contract_address \
             FROM asset_networks n JOIN assets a ON a.id = n.asset_id \
             WHERE n.chain_id = $1 ORDER BY n.id",
        )
        .bind(chain_id)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter()
            .map(|r| {
                let kind = match (r.kind.as_str(), r.contract_address) {
                    ("native", _) => NetworkKind::Native,
                    ("erc20", Some(contract)) => NetworkKind::Erc20 {
                        contract: contract.to_lowercase(),
                    },
                    _ => return Err(super::decode("bad network kind")),
                };
                Ok(ReconNetwork {
                    network_id: r.network_id,
                    asset_id: r.asset_id,
                    asset_code: r.asset_code,
                    scale: small(r.scale)?,
                    decimals: small(r.decimals)?,
                    kind,
                })
            })
            .collect()
    }

    async fn unswept_total(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        asset_id: Uuid,
    ) -> Result<Amount, DbError> {
        let mut c = conn.acquire().await?;
        let (sum,): (String,) = sqlx::query_as(
            "SELECT COALESCE(SUM(amount), 0)::text FROM wallet_deposits \
             WHERE chain_id = $1 AND asset_id = $2 AND status = 'credited' AND swept_at IS NULL",
        )
        .bind(chain_id)
        .bind(asset_id)
        .fetch_one(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        amount(&sum)
    }

    async fn raise_recon_alert(
        &self,
        conn: Conn<'_>,
        network: &ReconNetwork,
        chain_id: i64,
        figures: &ReconFigures,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let done = sqlx::query(
            "INSERT INTO wallet_reconciliation_alerts \
             (network_id, asset_id, chain_id, liabilities, on_chain, drift, raised_at) \
             VALUES ($1, $2, $3, $4::numeric, $5::numeric, $6::numeric, $7) \
             ON CONFLICT (network_id) DO NOTHING",
        )
        .bind(network.network_id)
        .bind(network.asset_id)
        .bind(chain_id)
        .bind(figures.liabilities.to_string())
        .bind(figures.on_chain.to_string())
        .bind(figures.drift.to_string())
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn clear_recon_alert(&self, conn: Conn<'_>, network_id: Uuid) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let done = sqlx::query("DELETE FROM wallet_reconciliation_alerts WHERE network_id = $1")
            .bind(network_id)
            .execute(&mut *c)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }
}
