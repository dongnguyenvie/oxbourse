//! `oxb_mod_wallet` holds withdrawal funds, captures them when a withdrawal confirms, credits
//! deposits and posts the gas of sweeps and withdrawals through the ledger (LED-10, LED-11,
//! WAL-11, WAL-21, WAL-22, WAL-33, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_ledger::Ledger;
use oxb_mod_wallet::ledger_port::{
    AccountKey, Amount, Book, EntryKind, HoldStatus, NewEntry, NewHold, NewPosting, Owner, Side,
    SubBalance, Uuid, WalletType,
};
use oxb_mod_wallet::{ChainGas, DepositCredit, Funds, WithdrawalCapture};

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

    async fn capture_withdrawal(
        &self,
        tx: &mut Tx<'_>,
        capture: &WithdrawalCapture,
    ) -> Result<Uuid, AppError> {
        let key = |owner: Owner| AccountKey {
            owner,
            asset_id: capture.asset_id,
            book: Book::Real,
            wallet_type: WalletType::Funding,
            sub_balance: SubBalance::Available,
        };
        let hot = self
            .ledger
            .account(
                tx,
                &key(Owner::System(format!("hot_wallet:{}", capture.asset_code))),
            )
            .await?;
        // amount + fee leave the member's locked balance; the hot wallet (debit-normal) is
        // credited with all of it, then the fee moves on to `fees`: the hot wallet ends down by
        // the amount that left on chain.
        let hold = self
            .ledger
            .capture_hold(
                tx,
                capture.hold_id,
                hot,
                EntryKind::Withdrawal,
                &format!("withdrawal:{}:capture", capture.withdrawal_id),
            )
            .await?
            .ok_or_else(|| AppError::internal("withdrawal hold not found"))?;
        let entry = hold
            .close_entry_id
            .filter(|_| hold.status == HoldStatus::Captured)
            .ok_or_else(|| AppError::internal("withdrawal hold was released, not captured"))?;
        if capture.fee.minor() > 0 {
            let fees = self
                .ledger
                .account(tx, &key(Owner::System("fees".to_owned())))
                .await?;
            self.ledger
                .post(
                    tx,
                    &NewEntry {
                        idempotency_key: format!("withdrawal:{}:fee", capture.withdrawal_id),
                        kind: EntryKind::Fee,
                        reference: Some(format!("withdrawal:{}", capture.withdrawal_id)),
                        reverses_entry_id: None,
                        postings: vec![
                            NewPosting {
                                account_id: hot,
                                side: Side::Debit,
                                amount: capture.fee,
                            },
                            NewPosting {
                                account_id: fees,
                                side: Side::Credit,
                                amount: capture.fee,
                            },
                        ],
                    },
                )
                .await?;
        }
        Ok(entry)
    }

    async fn post_gas(&self, tx: &mut Tx<'_>, gas: &ChainGas) -> Result<Uuid, AppError> {
        let key = |owner: Owner| AccountKey {
            owner,
            asset_id: gas.asset_id,
            book: Book::Real,
            wallet_type: WalletType::Funding,
            sub_balance: SubBalance::Available,
        };
        let fees = self
            .ledger
            .account(tx, &key(Owner::System("fees".to_owned())))
            .await?;
        let hot = self
            .ledger
            .account(
                tx,
                &key(Owner::System(format!("hot_wallet:{}", gas.asset_code))),
            )
            .await?;
        // The coin burnt as gas (a sweep's, WAL-33, or a withdrawal's, WAL-22) left the addresses
        // the exchange controls: the hot wallet (debit-normal) goes down, the expense comes out
        // of `fees` (credit-normal).
        let entry = NewEntry {
            idempotency_key: format!("{}:gas", gas.reference),
            kind: EntryKind::Fee,
            reference: Some(gas.reference.clone()),
            reverses_entry_id: None,
            postings: vec![
                NewPosting {
                    account_id: fees,
                    side: Side::Debit,
                    amount: gas.amount,
                },
                NewPosting {
                    account_id: hot,
                    side: Side::Credit,
                    amount: gas.amount,
                },
            ],
        };
        Ok(self.ledger.post(tx, &entry).await?.id)
    }

    async fn liabilities(&self, conn: Conn<'_>, asset_id: Uuid) -> Result<Amount, AppError> {
        self.ledger.liabilities(conn, asset_id).await
    }
}
