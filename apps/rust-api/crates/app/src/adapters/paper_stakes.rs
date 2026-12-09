//! `oxb_mod_paper` asks the binary tables whether a paper stake is open (PAP-6, ENG-583).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{DbError, Tx};
use oxb_mod_paper::PaperStakes;
use oxb_mod_paper::ledger_port::Uuid;

/// Reads `binary_orders` on the caller's transaction.
pub struct PaperStakesAdapter;

#[async_trait]
impl PaperStakes for PaperStakesAdapter {
    async fn has_open_stake(&self, tx: &mut Tx<'_>, member_id: Uuid) -> Result<bool, AppError> {
        let open: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM binary_orders \
             WHERE user_id = $1 AND book = 'paper' AND status = 'open')",
        )
        .bind(member_id)
        .fetch_one(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(open)
    }
}
