//! `oxb_mod_binary` consumes the ledger (ENG-583): the quote asset of a symbol and the settlement
//! entries, `binary_payout` from the `binary_pool` system account to the member's `binary` wallet
//! in the order's book (BIN-12, BIN-21, PAP-7).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_binary::ledger_port::{
    AccountKey, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid, WalletType,
};
use oxb_mod_binary::{BinaryLedger, POOL_ACCOUNT, Payout};
use oxb_mod_ledger::{Ledger, LedgerModule};

/// The ledger as the binary module's [`BinaryLedger`].
pub struct BinaryLedgerAdapter {
    ledger: Arc<Ledger>,
}

impl BinaryLedgerAdapter {
    /// Builds the ledger module only to reach its service: the constructor wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: LedgerModule::new(deps).ledger(),
        }
    }
}

#[async_trait]
impl BinaryLedger for BinaryLedgerAdapter {
    async fn asset_id(&self, conn: Conn<'_>, code: &str) -> Result<Option<Uuid>, AppError> {
        Ok(self.ledger.asset_by_code(conn, code).await?.map(|a| a.id))
    }

    async fn post_payout(&self, tx: &mut Tx<'_>, payout: &Payout) -> Result<(), AppError> {
        let key = |owner| AccountKey {
            owner,
            asset_id: payout.asset_id,
            book: payout.book,
            wallet_type: WalletType::Binary,
            sub_balance: SubBalance::Available,
        };
        let pool = self
            .ledger
            .account(tx, &key(Owner::System(POOL_ACCOUNT.to_owned())))
            .await?;
        let member = self
            .ledger
            .account(tx, &key(Owner::Member(payout.member_id)))
            .await?;
        self.ledger
            .post(
                tx,
                &NewEntry {
                    idempotency_key: payout.idempotency_key.clone(),
                    kind: EntryKind::BinaryPayout,
                    reference: Some(payout.reference.clone()),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: pool,
                            side: Side::Debit,
                            amount: payout.amount,
                        },
                        NewPosting {
                            account_id: member,
                            side: Side::Credit,
                            amount: payout.amount,
                        },
                    ],
                },
            )
            .await?;
        Ok(())
    }
}
