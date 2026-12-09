//! `oxb_mod_paper` consumes the ledger (ENG-583): the paper asset, a member's paper accounts and
//! the faucet entries, balanced against the `paper_faucet` system account (PAP-5).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_ledger::{Ledger, LedgerModule};
use oxb_mod_paper::ledger_port::{
    AccountKey, AssetRef, Book, MemberBalance, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid,
    WalletType,
};
use oxb_mod_paper::{FAUCET_ACCOUNT, PaperEntry, PaperLedger};

/// The ledger as the paper module's [`PaperLedger`].
pub struct PaperLedgerAdapter {
    ledger: Arc<Ledger>,
    assets: super::LedgerAssets,
}

impl PaperLedgerAdapter {
    /// Builds the ledger module only to reach its service: the constructor wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: LedgerModule::new(deps, Arc::new(super::LedgerAdmin::new(deps))).ledger(),
            assets: super::LedgerAssets::new(deps),
        }
    }
}

#[async_trait]
impl PaperLedger for PaperLedgerAdapter {
    async fn asset(&self, _conn: Conn<'_>) -> Result<AssetRef, AppError> {
        self.assets
            .enabled(oxb_mod_paper::ASSET_CODE)
            .await?
            .ok_or_else(|| AppError::internal("the paper asset is not in the registry"))
    }

    async fn balances(
        &self,
        conn: Conn<'_>,
        member_id: Uuid,
        asset_id: Uuid,
        lock: bool,
    ) -> Result<Vec<MemberBalance>, AppError> {
        self.ledger
            .member_balances(conn, member_id, asset_id, Book::Paper, lock)
            .await
    }

    async fn post(&self, tx: &mut Tx<'_>, entry: &PaperEntry) -> Result<(), AppError> {
        let key = |owner, wallet_type, sub_balance| AccountKey {
            owner,
            asset_id: entry.asset_id,
            book: Book::Paper,
            wallet_type,
            sub_balance,
        };
        let mut postings = Vec::with_capacity(entry.moves.len() + 1);
        let mut net: i128 = 0;
        for m in &entry.moves {
            let account_id = self
                .ledger
                .account(
                    tx,
                    &key(Owner::Member(entry.member_id), m.wallet, m.sub_balance),
                )
                .await?;
            net += m.delta;
            postings.push(NewPosting {
                account_id,
                side: if m.delta > 0 {
                    Side::Credit
                } else {
                    Side::Debit
                },
                amount: oxb_mod_paper::ledger_port::Amount::from_minor(m.delta.abs()),
            });
        }
        if net != 0 {
            let faucet = self
                .ledger
                .account(
                    tx,
                    &key(
                        Owner::System(FAUCET_ACCOUNT.to_owned()),
                        WalletType::Funding,
                        SubBalance::Available,
                    ),
                )
                .await?;
            postings.push(NewPosting {
                account_id: faucet,
                side: if net > 0 { Side::Debit } else { Side::Credit },
                amount: oxb_mod_paper::ledger_port::Amount::from_minor(net.abs()),
            });
        }
        self.ledger
            .post(
                tx,
                &NewEntry {
                    idempotency_key: entry.idempotency_key.clone(),
                    kind: entry.kind,
                    reference: Some(entry.reference.clone()),
                    reverses_entry_id: None,
                    postings,
                },
            )
            .await?;
        Ok(())
    }
}
