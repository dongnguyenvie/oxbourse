//! `resetPaperAccount` (PAP-1, PAP-6): paper USDT returns to the faucet amount.

use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::in_tx;
use oxb_mod_ledger_port::{EntryKind, Uuid};

use super::{PaperAccount, PaperEntry, UseCases};
use crate::domain;

impl UseCases {
    /// Resets the member's paper book: the faucet wallet holds the faucet amount and every other
    /// paper wallet is empty. The cooldown of the faucet is untouched.
    ///
    /// # Errors
    /// `OPERATION_IN_PROGRESS` (409) while paper funds are locked or a paper binary stake is open; a database or ledger error.
    pub async fn reset_paper_account(&self, member_id: Uuid) -> Result<PaperAccount, AppError> {
        let now = self.clock.now();
        let asset = self.ledger.asset(self.db.conn()).await?;
        let faucet = domain::faucet_minor(asset.scale)?;
        let asset_id = asset.id;
        let (repo, ledger, stakes) = (self.repo.clone(), self.ledger.clone(), self.stakes.clone());
        let (balances, last) = in_tx(&self.db, |tx| {
            Box::pin(async move {
                let row = repo.lock(tx, member_id, now).await?;
                let current = ledger
                    .balances(tx.conn(), member_id, asset_id, true)
                    .await?;
                // PAP-6: a paper stake is in `binary_pool`, not locked; the balance rows are
                // locked above, so a stake placed meanwhile waits and a placed one is seen.
                if stakes.has_open_stake(tx, member_id).await? {
                    return Err(AppError::conflict(
                        codes::OPERATION_IN_PROGRESS,
                        "a paper binary stake is open",
                    ));
                }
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

// Tested on the booted app in `crates/app/tests/paper_http.rs` (`reset_paper_account_http`).
