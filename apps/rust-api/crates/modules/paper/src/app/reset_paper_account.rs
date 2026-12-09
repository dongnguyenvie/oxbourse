//! `resetPaperAccount` (PAP-1, PAP-6): paper USDT returns to the faucet amount.

use oxb_kernel_core::AppError;
use oxb_kernel_db::in_tx;
use oxb_mod_ledger_port::{EntryKind, Uuid};

use super::{PaperAccount, PaperEntry, UseCases};
use crate::domain;

impl UseCases {
    /// Resets the member's paper book: the faucet wallet holds the faucet amount and every other
    /// paper wallet is empty. The cooldown of the faucet is untouched.
    ///
    /// # Errors
    /// `OPERATION_IN_PROGRESS` (409) while paper funds are locked; a database or ledger error.
    pub async fn reset_paper_account(&self, member_id: Uuid) -> Result<PaperAccount, AppError> {
        let now = self.clock.now();
        let asset = self.ledger.asset(self.db.conn()).await?;
        let faucet = domain::faucet_minor(asset.scale)?;
        let asset_id = asset.id;
        let (repo, ledger) = (self.repo.clone(), self.ledger.clone());
        let (balances, last) = in_tx(&self.db, |tx| {
            Box::pin(async move {
                let row = repo.lock(tx, member_id, now).await?;
                let current = ledger
                    .balances(tx.conn(), member_id, asset_id, true)
                    .await?;
                let moves = domain::reset_moves(&current, faucet)?;
                if !moves.is_empty() {
                    ledger
                        .post(
                            tx,
                            &PaperEntry {
                                member_id,
                                asset_id,
                                idempotency_key: format!(
                                    "paper:reset:{member_id}:{}",
                                    row.resets + 1
                                ),
                                kind: EntryKind::Adjustment,
                                reference: format!("paper:reset:{member_id}"),
                                moves,
                            },
                        )
                        .await?;
                }
                repo.record_reset(tx, member_id, now).await?;
                let balances = ledger
                    .balances(tx.conn(), member_id, asset_id, false)
                    .await?;
                Ok::<_, AppError>((balances, row.last_claimed_at))
            })
        })
        .await?;
        self.view(&asset, &balances, last)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: resetPaperAccount rules (back to faucet amount, locked refusal)"]
    fn reset_paper_account_rules() {}
}
