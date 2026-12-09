//! `adminApproveLedgerAdjustment` (XAD-31): the second staff member posts the adjustment.

use oxb_kernel_core::AppError;
use oxb_mod_ledger_port::{
    AccountKey, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid,
};

use super::admin_request_ledger_adjustment::{ENTITY, snapshot};
use super::{Meta, UseCases};
use crate::domain::adjustment::{self, Adjustment, AdjustmentStatus};
use crate::infra::adjustments as store;

const ACTION_APPROVE: &str = "ledger.adjustment.approve";

impl UseCases {
    /// Approves a pending adjustment requested by another staff member (four-eyes): posts one
    /// balanced `adjustment` entry between the member's `available` account and the system
    /// account `adjustment`, closes the request and writes the audit row, in one transaction.
    /// A debit that would make the member negative is refused (LED-6) and the request stays
    /// pending.
    ///
    /// # Errors
    /// `NOT_FOUND`, `ADJUSTMENT_DECIDED`, `FOUR_EYES_REQUIRED`, `INSUFFICIENT_FUNDS`, a database
    /// error.
    pub async fn approve_ledger_adjustment(
        &self,
        staff_id: Uuid,
        id: Uuid,
        note: Option<String>,
        meta: &Meta,
    ) -> Result<Adjustment, AppError> {
        let mut tx = self.db.begin().await?;
        let result = self.approve_in(&mut tx, staff_id, id, note, meta).await;
        match result {
            Ok(a) => {
                tx.commit().await?;
                Ok(a)
            }
            Err(e) => {
                let _ = tx.rollback().await;
                Err(e)
            }
        }
    }

    async fn approve_in(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        staff_id: Uuid,
        id: Uuid,
        note: Option<String>,
        meta: &Meta,
    ) -> Result<Adjustment, AppError> {
        let before = store::lock(tx, id)
            .await?
            .ok_or_else(|| AppError::not_found(""))?;
        before.decidable_by(staff_id)?;
        let key = |owner| AccountKey {
            owner,
            asset_id: before.asset_id,
            book: before.book,
            wallet_type: before.wallet_type,
            sub_balance: SubBalance::Available,
        };
        let member = self
            .ledger
            .account(tx, &key(Owner::Member(before.member_id)))
            .await?;
        let system = self
            .ledger
            .account(
                tx,
                &key(Owner::System(adjustment::SYSTEM_ACCOUNT.to_owned())),
            )
            .await?;
        // A credit adjustment credits the member (its normal side) and debits the system account.
        let (debit, credit) = match before.side {
            Side::Credit => (system, member),
            Side::Debit => (member, system),
        };
        let posted = self
            .ledger
            .post(
                tx,
                &NewEntry {
                    idempotency_key: before.idempotency_key(),
                    kind: EntryKind::Adjustment,
                    reference: Some(format!("adjustment:{id}")),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: debit,
                            side: Side::Debit,
                            amount: before.amount,
                        },
                        NewPosting {
                            account_id: credit,
                            side: Side::Credit,
                            amount: before.amount,
                        },
                    ],
                },
            )
            .await?;
        let after = Adjustment {
            status: AdjustmentStatus::Approved,
            decided_by: Some(staff_id),
            decision_note: note.and_then(|n| adjustment::reason(&n)),
            entry_id: Some(posted.id),
            decided_at: Some(self.clock.now()),
            ..before.clone()
        };
        store::decide(tx, &after).await?;
        self.record(
            tx,
            &staff_id.to_string(),
            ACTION_APPROVE,
            ENTITY,
            &id.to_string(),
            Some(snapshot(&before)),
            Some(snapshot(&after)),
            meta,
        )
        .await?;
        Ok(after)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: integration: approval by the requester is FOUR_EYES_REQUIRED; a second approval is ADJUSTMENT_DECIDED; an approved credit posts one balanced adjustment entry"]
    fn approve_ledger_adjustment_rules() {}
}
