use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_db::in_tx;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid,
    WalletType,
};

use super::UseCases;

/// What `createTransfer` returns (LED-30).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateTransfer {
    pub entry_id: Uuid,
    pub created_at_unix_ms: i64,
    /// True when the idempotency key was used before with the same payload: nothing was written
    /// and this is the first result (LED-20, XAP-2).
    pub replayed: bool,
}

/// What `createTransfer` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateTransferInput {
    pub member_id: Uuid,
    pub asset_id: Uuid,
    pub book: Book,
    pub from: WalletType,
    pub to: WalletType,
    pub amount: Amount,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
}

impl UseCases {
    /// Moves available funds between two wallets of the member in one `transfer` entry (LED-30):
    /// debit the source wallet's `available`, credit the destination's. Repeating a key returns
    /// the first result (LED-20); a short source → `INSUFFICIENT_FUNDS` (LED-6).
    ///
    /// # Errors
    /// `VALIDATION_FAILED` (same wallet, amount ≤ 0), `INSUFFICIENT_FUNDS`,
    /// `IDEMPOTENCY_CONFLICT`, a database error.
    pub async fn create_transfer(
        &self,
        input: CreateTransferInput,
    ) -> Result<CreateTransfer, AppError> {
        if input.from == input.to {
            return Err(AppError::validation([FieldError::new(
                "body.to",
                "expected a wallet other than from",
            )]));
        }
        if input.amount.minor() <= 0 {
            return Err(AppError::validation([FieldError::new(
                "body.amount",
                "expected an amount > 0",
            )]));
        }
        // One key per member: another member's key never collides with it (LED-20).
        let key = format!("transfer:{}:{}", input.member_id, input.idempotency_key);
        let ledger = self.ledger.clone();
        let posted = in_tx(&self.db, |tx| {
            Box::pin(async move {
                let account = |wallet_type| AccountKey {
                    owner: Owner::Member(input.member_id),
                    asset_id: input.asset_id,
                    book: input.book,
                    wallet_type,
                    sub_balance: SubBalance::Available,
                };
                let from = ledger.account(tx, &account(input.from)).await?;
                let to = ledger.account(tx, &account(input.to)).await?;
                ledger
                    .post(
                        tx,
                        &NewEntry {
                            idempotency_key: key,
                            kind: EntryKind::Transfer,
                            reference: None,
                            reverses_entry_id: None,
                            postings: vec![
                                NewPosting {
                                    account_id: from,
                                    side: Side::Debit,
                                    amount: input.amount,
                                },
                                NewPosting {
                                    account_id: to,
                                    side: Side::Credit,
                                    amount: input.amount,
                                },
                            ],
                        },
                    )
                    .await
            })
        })
        .await?;
        Ok(CreateTransfer {
            entry_id: posted.id,
            created_at_unix_ms: posted.created_at_unix_ms,
            replayed: posted.replayed,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: createTransfer rules (LED-30, LED-20)"]
    fn create_transfer_rules() {}
}
