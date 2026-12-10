//! `oxb_mod_ledger`'s reconciliation counts the futures position margin as a lock source next to
//! holds (LED-10, LED-53, FUT-25): the futures module reads its own positions on the run's
//! snapshot transaction (ENG-567, ENG-583); this adapter maps the types only.

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_futures::app::accounts::position_margins;
use oxb_mod_ledger::app::LockSource;
use oxb_mod_ledger::domain::reconcile::SourceLock;
use oxb_mod_ledger_port::{Book, WalletType};

/// The futures position margin, kept in the members' futures `locked` of the real book (FUT-25).
pub struct LedgerFutures;

#[async_trait]
impl LockSource for LedgerFutures {
    async fn locks(&self, tx: &mut Tx<'_>) -> Result<Vec<SourceLock>, AppError> {
        Ok(position_margins(tx.conn())
            .await?
            .into_iter()
            .map(|m| SourceLock {
                member: m.member,
                asset_id: m.asset_id,
                book: Book::Real,
                wallet_type: WalletType::Futures,
                amount: m.margin,
            })
            .collect())
    }
}
