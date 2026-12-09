//! `claimPaperFunds` (PAP-1): credits 10 000 USDT (paper) to the funding wallet, at most once per
//! 24 h.

use oxb_kernel_core::AppError;
use oxb_kernel_db::in_tx;
use oxb_mod_ledger_port::{EntryKind, SubBalance, Uuid};

use super::{PaperAccount, PaperEntry, UseCases};
use crate::domain::{self, Move};

impl UseCases {
    /// Claims the faucet for `member_id`: the cooldown row and the ledger entry commit together.
    ///
    /// # Errors
    /// `RATE_LIMITED` (429, with the wait) inside the 24 h window; a database or ledger error.
    pub async fn claim_paper_funds(&self, member_id: Uuid) -> Result<PaperAccount, AppError> {
        let now = self.clock.now();
        let asset = self.ledger.asset(self.db.conn()).await?;
        let faucet = domain::faucet_minor(asset.scale)?;
        let asset_id = asset.id;
        let (repo, ledger) = (self.repo.clone(), self.ledger.clone());
        let (balances, last) = in_tx(&self.db, |tx| {
            Box::pin(async move {
                let row = repo.lock(tx, member_id, now).await?;
                if let Some(next) = domain::next_claim_at(row.last_claimed_at, now) {
                    return Err(AppError::rate_limited_for(
                        (next - now).to_std().unwrap_or_default(),
                    ));
                }
                ledger
                    .post(
                        tx,
                        &PaperEntry {
                            member_id,
                            asset_id,
                            idempotency_key: format!("paper:claim:{member_id}:{}", row.claims + 1),
                            kind: EntryKind::Deposit,
                            reference: format!("paper:claim:{member_id}"),
                            moves: vec![Move {
                                wallet: domain::FAUCET_WALLET,
                                sub_balance: SubBalance::Available,
                                delta: faucet,
                            }],
                        },
                    )
                    .await?;
                repo.record_claim(tx, member_id, now).await?;
                let balances = ledger
                    .balances(tx.conn(), member_id, asset_id, false)
                    .await?;
                Ok::<_, AppError>((balances, Some(now)))
            })
        })
        .await?;
        self.view(&asset, &balances, last)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: claimPaperFunds rules (credit once, cooldown, concurrent claims)"]
    fn claim_paper_funds_rules() {}
}
