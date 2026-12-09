//! `oxb_mod_binary` consumes the ledger (ENG-583): the quote asset and the stake entry, from the
//! member's `binary` wallet to the `binary_pool` system account of the same book (BIN-10, PAP-7).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_binary::ledger_port::{
    AccountKey, Amount, AssetRef, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance,
    WalletType,
};
use oxb_mod_binary::{ASSET_CODE, BinaryLedger, POOL_ACCOUNT, StakeEntry};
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
    async fn asset(&self, conn: Conn<'_>) -> Result<AssetRef, AppError> {
        self.ledger
            .asset_by_code(conn, ASSET_CODE)
            .await?
            .ok_or_else(|| AppError::internal("the binary quote asset is not in the registry"))
    }

    async fn post_stake(&self, tx: &mut Tx<'_>, entry: &StakeEntry) -> Result<(), AppError> {
        let key = |owner| AccountKey {
            owner,
            asset_id: entry.asset_id,
            book: entry.book,
            wallet_type: WalletType::Binary,
            sub_balance: SubBalance::Available,
        };
        let member = self
            .ledger
            .account(tx, &key(Owner::Member(entry.member_id)))
            .await?;
        let pool = self
            .ledger
            .account(tx, &key(Owner::System(POOL_ACCOUNT.to_owned())))
            .await?;
        let amount = Amount::from_minor(entry.amount);
        self.ledger
            .post(
                tx,
                &NewEntry {
                    idempotency_key: entry.idempotency_key.clone(),
                    kind: EntryKind::BinaryStake,
                    reference: Some(entry.reference.clone()),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: member,
                            side: Side::Debit,
                            amount,
                        },
                        NewPosting {
                            account_id: pool,
                            side: Side::Credit,
                            amount,
                        },
                    ],
                },
            )
            .await?;
        Ok(())
    }
}
