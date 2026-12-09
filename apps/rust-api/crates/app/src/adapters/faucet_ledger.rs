//! `oxb_mod_faucet` posts its grants through the ledger (FCT-11, LED-2, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_faucet::ledger_port::{
    AccountKey, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid, WalletType,
};
use oxb_mod_faucet::{Funds, GrantPosting};
use oxb_mod_ledger::Ledger;

/// The owner name of the faucet's system account (`system:faucet`, FCT-11).
const FAUCET_ACCOUNT: &str = "faucet";

/// The ledger's [`Ledger`] as the faucet module's [`Funds`].
pub struct FaucetLedger {
    ledger: Arc<Ledger>,
}

impl FaucetLedger {
    /// The ledger service on the shared clock: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Arc::new(Ledger::new(deps.clock.clone())),
        }
    }
}

#[async_trait]
impl Funds for FaucetLedger {
    async fn post_grant(&self, tx: &mut Tx<'_>, grant: &GrantPosting) -> Result<Uuid, AppError> {
        let key = |owner: Owner| AccountKey {
            owner,
            asset_id: grant.asset_id,
            book: Book::Real,
            wallet_type: WalletType::Funding,
            sub_balance: SubBalance::Available,
        };
        // Credit-normal, so its balance is minus the total issued and the chain reconciliation's
        // liabilities net faucet money out (FCT-13).
        let faucet = self
            .ledger
            .account(tx, &key(Owner::System(FAUCET_ACCOUNT.to_owned())))
            .await?;
        let member = self
            .ledger
            .account(tx, &key(Owner::Member(grant.member_id)))
            .await?;
        let reference = format!("faucet:{}", grant.grant_id);
        let entry = NewEntry {
            idempotency_key: reference.clone(),
            kind: EntryKind::Faucet,
            reference: Some(reference),
            reverses_entry_id: None,
            postings: vec![
                NewPosting {
                    account_id: faucet,
                    side: Side::Debit,
                    amount: grant.amount,
                },
                NewPosting {
                    account_id: member,
                    side: Side::Credit,
                    amount: grant.amount,
                },
            ],
        };
        Ok(self.ledger.post(tx, &entry).await?.id)
    }
}
