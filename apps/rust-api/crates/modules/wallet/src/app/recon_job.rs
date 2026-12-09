//! Chain reconciliation (WAL-27, WAL-35): job `wallet.chain-reconcile`. Per network of the chain of
//! `CHAIN_RPC_URL`, the ledger's liabilities of the asset (members' available and locked, which
//! holds the pending withdrawals, and system liabilities) are set against what the chain holds:
//! the hot wallet, the cold address (`CHAIN_COLD_ADDRESS`) and the credited deposits not yet swept
//! (the coins still on deposit addresses). A drift above `RECON_TOLERANCE`, either way, raises one
//! alert per excursion. A run reads and alerts; it never corrects a balance.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_queue::{JobError, JobResult};
use oxb_infra_signer::KeyRef;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError};
use oxb_kernel_money::Amount;
use oxb_mod_wallet_port::ChainDrifted;
use uuid::Uuid;

use super::UseCases;
use crate::domain::{
    NetworkKind, ReconNetwork, chain_drift, drift_exceeds, ledger_amount, parse_address,
};

/// The tables the reconciliation reads and the alerts it keeps.
#[async_trait]
pub trait ReconStore: Send + Sync {
    /// The networks of `chain_id`.
    async fn recon_networks(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
    ) -> Result<Vec<ReconNetwork>, DbError>;
    /// Σ ledger amount of the asset's `credited` deposits on `chain_id` not yet swept (WAL-33):
    /// the coins still on deposit addresses.
    async fn unswept_total(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        asset_id: Uuid,
    ) -> Result<Amount, DbError>;
    /// Opens the alert of a network; `false` when it is already open.
    async fn raise_recon_alert(
        &self,
        conn: Conn<'_>,
        network: &ReconNetwork,
        chain_id: i64,
        figures: &ReconFigures,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    /// Closes the alert of a network back within tolerance; whether one was open.
    async fn clear_recon_alert(&self, conn: Conn<'_>, network_id: Uuid) -> Result<bool, DbError>;
}

/// The figures of one reconciled network, ledger minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconFigures {
    pub liabilities: Amount,
    pub on_chain: Amount,
    /// `on_chain − liabilities`.
    pub drift: Amount,
}

impl UseCases {
    /// One run of `wallet.chain-reconcile` (module doc). A network that fails is logged and left
    /// for the next run; the others go on.
    pub async fn run_chain_reconcile(&self) -> JobResult {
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
            .map_err(|e| JobError::retry(e.to_string()))?
            .to_hex();
        let cold = match self.recon.cold_address.as_deref() {
            Some(a) => {
                let parsed = parse_address(a).map(|c| c.to_lowercase());
                if parsed.is_none() {
                    tracing::error!(
                        "CHAIN_COLD_ADDRESS is not an address: the cold balance is not counted"
                    );
                }
                parsed
            }
            None => None,
        };
        let networks = self
            .recon_store
            .recon_networks(self.db.conn(), chain_id)
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let (mut ok, mut drifted, mut errors) = (0u32, 0u32, 0u32);
        for n in &networks {
            match self
                .reconcile_network(chain_id, n, &hot, cold.as_deref())
                .await
            {
                Ok(true) => drifted += 1,
                Ok(false) => ok += 1,
                Err(e) => {
                    errors += 1;
                    tracing::error!(
                        network_id = %n.network_id,
                        asset = %n.asset_code,
                        error = %e,
                        "wallet_chain_reconcile_step_failed"
                    );
                }
            }
        }
        tracing::info!(chain_id, ok, drifted, errors, "wallet_chain_reconcile_ok");
        Ok(())
    }

    /// Reconciles one network; whether it is above tolerance.
    async fn reconcile_network(
        &self,
        chain_id: i64,
        n: &ReconNetwork,
        hot: &str,
        cold: Option<&str>,
    ) -> Result<bool, AppError> {
        let mut holders = vec![hot];
        holders.extend(cold);
        let mut on_chain = Amount::from_minor(0);
        for h in holders {
            let raw = match &n.kind {
                NetworkKind::Native => self.writer.native_balance(h).await?,
                NetworkKind::Erc20 { contract } => self.writer.token_balance(contract, h).await?,
            };
            let held = ledger_amount(raw, n.scale, n.decimals)
                .ok_or_else(|| AppError::internal("chain balance out of range"))?;
            on_chain = on_chain
                .checked_add(held)
                .map_err(|_| AppError::internal("chain balance out of range"))?;
        }
        let unswept = self
            .recon_store
            .unswept_total(self.db.conn(), chain_id, n.asset_id)
            .await?;
        on_chain = on_chain
            .checked_add(unswept)
            .map_err(|_| AppError::internal("chain balance out of range"))?;
        let liabilities = self.funds.liabilities(self.db.conn(), n.asset_id).await?;
        let drift = chain_drift(on_chain, liabilities)
            .ok_or_else(|| AppError::internal("drift out of range"))?;
        let figures = ReconFigures {
            liabilities,
            on_chain,
            drift,
        };
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let exceeds = drift_exceeds(drift, self.recon.tolerance);
        if exceeds {
            if self
                .recon_store
                .raise_recon_alert(tx.conn(), n, chain_id, &figures, now)
                .await?
            {
                self.publish_chain_drifted(
                    &mut tx,
                    &ChainDrifted {
                        network_id: n.network_id,
                        asset_id: n.asset_id,
                        chain_id,
                    },
                )
                .await?;
                tracing::error!(
                    chain_id,
                    network_id = %n.network_id,
                    asset = %n.asset_code,
                    liabilities = %liabilities,
                    on_chain = %on_chain,
                    drift = %drift,
                    alert = "wallet_chain_drift",
                    "chain balances differ from the ledger liabilities by more than the tolerance"
                );
            }
        } else {
            self.recon_store
                .clear_recon_alert(tx.conn(), n.network_id)
                .await?;
        }
        tx.commit().await?;
        Ok(exceeds)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: integration: a hot balance short of the ledger liabilities by more than the tolerance raises one alert and one outbox event; back within clears it"]
    fn run_chain_reconcile_alerts() {}
}
