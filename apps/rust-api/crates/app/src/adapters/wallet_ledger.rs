//! `oxb_mod_wallet` holds withdrawal funds and credits deposits through the ledger (LED-10,
//! LED-11, WAL-11, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_ledger::Ledger;
use oxb_mod_wallet::ledger_port::{
    AccountKey, Book, EntryKind, NewEntry, NewHold, NewPosting, Owner, Side, SubBalance, Uuid,
    WalletType,
};
use oxb_mod_wallet::{DepositCredit, Funds};

/// The ledger's [`Ledger`] as the wallet module's [`Funds`].
pub struct WalletLedger {
    ledger: Arc<Ledger>,
}

impl WalletLedger {
    /// The ledger service on the shared clock: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Arc::new(Ledger::new(deps.clock.clone())),
        }
    }
}

#[async_trait]
impl Funds for WalletLedger {
    async fn place_hold(&self, tx: &mut Tx<'_>, hold: &NewHold) -> Result<Uuid, AppError> {
        Ok(self.ledger.place_hold(tx, hold).await?.id)
    }

    async fn release_hold(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        idempotency_key: &str,
    ) -> Result<(), AppError> {
        self.ledger
            .release_hold(tx, hold_id, idempotency_key)
            .await?
            .map(|_| ())
            .ok_or_else(|| AppError::internal("withdrawal hold not found"))
    }

    async fn credit_deposit(
        &self,
        tx: &mut Tx<'_>,
        credit: &DepositCredit,
    ) -> Result<Uuid, AppError> {
        let key = |owner: Owner| AccountKey {
            owner,
            asset_id: credit.asset_id,
            book: Book::Real,
            wallet_type: WalletType::Funding,
            sub_balance: SubBalance::Available,
        };
        let hot = self
            .ledger
            .account(
                tx,
                &key(Owner::System(format!("hot_wallet:{}", credit.asset_code))),
            )
            .await?;
        let member = self
            .ledger
            .account(tx, &key(Owner::Member(credit.member_id)))
            .await?;
        let entry = NewEntry {
            idempotency_key: credit.idempotency_key.clone(),
            kind: EntryKind::Deposit,
            reference: Some(credit.reference.clone()),
            reverses_entry_id: None,
            postings: vec![
                NewPosting {
                    account_id: hot,
                    side: Side::Debit,
                    amount: credit.amount,
                },
                NewPosting {
                    account_id: member,
                    side: Side::Credit,
                    amount: credit.amount,
                },
            ],
        };
        Ok(self.ledger.post(tx, &entry).await?.id)
    }
}
