use oxb_kernel_core::{AppError, codes};

use super::admin_create_spot_market::{AUDIT_ENTITY_SPOT_MARKET, state};
use super::gateway::market_of;
use super::{ListSpotMarkets, Meta, UseCases};
use crate::domain::MarketStatus;
use crate::infra;

/// The audit action of a halt.
pub const AUDIT_ACTION_MARKET_HALT: &str = "spot_market.halt";
/// The audit action of a resume.
pub const AUDIT_ACTION_MARKET_RESUME: &str = "spot_market.resume";

impl UseCases {
    /// Halts a market: new orders are refused, cancels stay (SPT-9, XAD-21). A repeat is a no-op.
    ///
    /// # Errors
    /// 404 `UNKNOWN_SYMBOL`; a database error.
    pub async fn admin_halt_spot_market(
        &self,
        actor_id: &str,
        symbol: &str,
        meta: Meta,
    ) -> Result<ListSpotMarkets, AppError> {
        self.set_market_status(
            actor_id,
            symbol,
            MarketStatus::Halted,
            AUDIT_ACTION_MARKET_HALT,
            meta,
        )
        .await
    }

    /// Resumes a halted market; the book is as it was (SPT-9). A repeat is a no-op.
    ///
    /// # Errors
    /// 404 `UNKNOWN_SYMBOL`; a database error.
    pub async fn admin_resume_spot_market(
        &self,
        actor_id: &str,
        symbol: &str,
        meta: Meta,
    ) -> Result<ListSpotMarkets, AppError> {
        self.set_market_status(
            actor_id,
            symbol,
            MarketStatus::Trading,
            AUDIT_ACTION_MARKET_RESUME,
            meta,
        )
        .await
    }

    async fn set_market_status(
        &self,
        actor_id: &str,
        symbol: &str,
        target: MarketStatus,
        action: &str,
        meta: Meta,
    ) -> Result<ListSpotMarkets, AppError> {
        let mut tx = self.db.begin().await.map_err(AppError::internal)?;
        let result = self
            .change_status(&mut tx, actor_id, symbol, target, action, &meta)
            .await;
        match result {
            Ok(market) => {
                tx.commit().await.map_err(AppError::internal)?;
                let served = self.engine.shards.contains_key(&market.symbol);
                Ok((market, served))
            }
            Err(e) => {
                let _ = tx.rollback().await;
                Err(e)
            }
        }
    }

    async fn change_status(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        actor_id: &str,
        symbol: &str,
        target: MarketStatus,
        action: &str,
        meta: &Meta,
    ) -> Result<crate::domain::Market, AppError> {
        let row = infra::market_for_update(tx, symbol)
            .await?
            .ok_or_else(|| AppError::new(404, codes::UNKNOWN_SYMBOL, "no such spot market"))?;
        let before = market_of(&row)?;
        if before.status == target {
            return Ok(before);
        }
        infra::set_market_status(tx, symbol, target.as_str()).await?;
        let mut after = before.clone();
        after.status = target;
        self.record(
            tx,
            actor_id,
            action,
            AUDIT_ENTITY_SPOT_MARKET,
            symbol,
            Some(state(&before)),
            Some(state(&after)),
            meta,
        )
        .await?;
        Ok(after)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminHaltSpotMarket and adminResumeSpotMarket rules (SPT-9)"]
    fn admin_set_status_rules() {}
}
