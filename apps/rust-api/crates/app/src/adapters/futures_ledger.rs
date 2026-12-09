//! `oxb_mod_futures` holds, moves and reads member funds of the futures wallet through the ledger
//! (LED-10..13, RSK-12, FUT-13; ENG-583).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_futures::app::{Funds, FundsAccount, FundsEntry, NewHold};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, HoldCapture, NewEntry, NewPosting, Owner, SubBalance, WalletType,
};
use uuid::Uuid;

/// The ledger as the futures module's [`Funds`].
pub struct FuturesLedger {
    ledger: Ledger,
}

impl FuturesLedger {
    /// The ledger on the shared clock: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Ledger::new(deps.clock.clone()),
        }
    }
}

/// The futures-wallet account of `owner` in the real book.
fn key(owner: Owner, asset_id: Uuid, sub_balance: SubBalance) -> AccountKey {
    AccountKey {
        owner,
        asset_id,
        book: Book::Real,
        wallet_type: WalletType::Futures,
        sub_balance,
    }
}

#[async_trait]
impl Funds for FuturesLedger {
    async fn hold(&self, tx: &mut Tx<'_>, hold: &NewHold) -> Result<Uuid, AppError> {
        Ok(self.ledger.place_hold(tx, hold).await?.id)
    }

    async fn release(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        idempotency_key: &str,
    ) -> Result<(), AppError> {
        self.ledger
            .release_hold(tx, hold_id, idempotency_key)
            .await
            .map(|_| ())
    }

    async fn available(
        &self,
        tx: &mut Tx<'_>,
        member: Uuid,
        asset_id: Uuid,
    ) -> Result<i128, AppError> {
        let account = self
            .ledger
            .account(
                tx,
                &key(Owner::Member(member), asset_id, SubBalance::Available),
            )
            .await?;
        let balances = self.ledger.balances(tx.conn(), &[account]).await?;
        Ok(balances.first().map_or(0, |b| b.balance.minor()))
    }

    async fn post(&self, tx: &mut Tx<'_>, entry: &FundsEntry) -> Result<(), AppError> {
        let mut postings = Vec::with_capacity(entry.postings.len());
        let mut captures = Vec::new();
        for p in &entry.postings {
            let account_key = match &p.account {
                FundsAccount::Available(m) => {
                    key(Owner::Member(*m), entry.asset_id, SubBalance::Available)
                }
                FundsAccount::Locked(m) => {
                    key(Owner::Member(*m), entry.asset_id, SubBalance::Locked)
                }
                FundsAccount::Hold { member, hold } => {
                    captures.push(HoldCapture {
                        hold_id: *hold,
                        amount: Amount::from_minor(p.amount),
                    });
                    key(Owner::Member(*member), entry.asset_id, SubBalance::Locked)
                }
                FundsAccount::System(name) => key(
                    Owner::System(name.clone()),
                    entry.asset_id,
                    SubBalance::Available,
                ),
            };
            postings.push(NewPosting {
                account_id: self.ledger.account(tx, &account_key).await?,
                side: p.side,
                amount: Amount::from_minor(p.amount),
            });
        }
        let new = NewEntry {
            idempotency_key: entry.idempotency_key.clone(),
            kind: entry.kind,
            reference: entry.reference.clone(),
            reverses_entry_id: None,
            postings,
        };
        if captures.is_empty() {
            self.ledger.post(tx, &new).await?;
        } else {
            self.ledger.post_capturing(tx, &new, &captures).await?;
        }
        Ok(())
    }

    async fn system_balance(
        &self,
        tx: &mut Tx<'_>,
        name: &str,
        asset_id: Uuid,
    ) -> Result<i128, AppError> {
        let account = self
            .ledger
            .account(
                tx,
                &key(
                    Owner::System(name.to_owned()),
                    asset_id,
                    SubBalance::Available,
                ),
            )
            .await?;
        let balances = self.ledger.balances(tx.conn(), &[account]).await?;
        Ok(balances.first().map_or(0, |b| b.balance.minor()))
    }
}
