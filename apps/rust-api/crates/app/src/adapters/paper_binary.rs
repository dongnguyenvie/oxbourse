//! `oxb_mod_paper` asks the binary module whether a paper stake is open (PAP-6, ENG-583): it
//! forwards to `oxb_mod_binary::OpenPaperStakes`, so `binary_orders` is read only by its owner
//! (ENG-567).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_binary::OpenPaperStakes;
use oxb_mod_paper::PaperStakes;
use oxb_mod_paper::ledger_port::Uuid;

/// The binary module's open paper stakes as the paper module's [`PaperStakes`], on the caller's
/// transaction.
pub struct PaperStakesAdapter;

#[async_trait]
impl PaperStakes for PaperStakesAdapter {
    async fn has_open_stake(&self, tx: &mut Tx<'_>, member_id: Uuid) -> Result<bool, AppError> {
        OpenPaperStakes.any(tx, member_id).await
    }
}
