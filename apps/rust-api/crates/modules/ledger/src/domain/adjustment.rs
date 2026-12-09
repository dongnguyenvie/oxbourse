//! Four-eyes adjustments (XAD-31, LED-4): a staff member requests a change of one member wallet,
//! a second staff member approves it (one balanced `adjustment` entry) or rejects it.

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, codes};
use oxb_mod_ledger_port::{Amount, Book, Side, Uuid, WalletType};

/// The system account the other side of every adjustment entry posts to (LED-1).
pub const SYSTEM_ACCOUNT: &str = "adjustment";

/// Longest reason or decision note, in characters.
pub const REASON_MAX: usize = 500;

/// Where an adjustment is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustmentStatus {
    /// Waiting for a second staff member.
    Pending,
    /// Posted.
    Approved,
    /// Closed without an entry.
    Rejected,
}

impl AdjustmentStatus {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            AdjustmentStatus::Pending => "pending",
            AdjustmentStatus::Approved => "approved",
            AdjustmentStatus::Rejected => "rejected",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> AdjustmentStatus {
        match s {
            "approved" => AdjustmentStatus::Approved,
            "rejected" => AdjustmentStatus::Rejected,
            _ => AdjustmentStatus::Pending,
        }
    }
}

/// A recorded adjustment request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adjustment {
    pub id: Uuid,
    pub member_id: Uuid,
    pub asset_id: Uuid,
    pub book: Book,
    pub wallet_type: WalletType,
    /// `Credit` raises the member's available balance, `Debit` lowers it.
    pub side: Side,
    pub amount: Amount,
    pub reason: String,
    pub status: AdjustmentStatus,
    pub requested_by: Uuid,
    pub decided_by: Option<Uuid>,
    pub decision_note: Option<String>,
    pub entry_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
}

impl Adjustment {
    /// The idempotency key of its entry: one entry per adjustment, whatever retries (LED-20).
    #[must_use]
    pub fn idempotency_key(&self) -> String {
        format!("adjustment:{}", self.id)
    }

    /// May `staff_id` decide it? Only while pending, and never its requester (four-eyes).
    ///
    /// # Errors
    /// `ADJUSTMENT_DECIDED` (409), `FOUR_EYES_REQUIRED` (403).
    pub fn decidable_by(&self, staff_id: Uuid) -> Result<(), AppError> {
        if self.status != AdjustmentStatus::Pending {
            return Err(AppError::conflict(codes::ADJUSTMENT_DECIDED, ""));
        }
        if self.requested_by == staff_id {
            return Err(AppError::forbidden(codes::FOUR_EYES_REQUIRED, ""));
        }
        Ok(())
    }
}

/// A trimmed reason of 1..=[`REASON_MAX`] characters, or `None`.
#[must_use]
pub fn reason(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty() && t.chars().count() <= REASON_MAX).then(|| t.to_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn pending(requested_by: Uuid) -> Adjustment {
        Adjustment {
            id: Uuid::now_v7(),
            member_id: Uuid::now_v7(),
            asset_id: Uuid::now_v7(),
            book: Book::Real,
            wallet_type: WalletType::Spot,
            side: Side::Credit,
            amount: Amount::from_minor(5),
            reason: "fix".into(),
            status: AdjustmentStatus::Pending,
            requested_by,
            decided_by: None,
            decision_note: None,
            entry_id: None,
            created_at: Utc::now(),
            decided_at: None,
        }
    }

    #[test]
    fn four_eyes_rules() {
        let (alice, bob) = (Uuid::now_v7(), Uuid::now_v7());
        let mut a = pending(alice);
        assert!(a.decidable_by(bob).is_ok());
        let e = a.decidable_by(alice).unwrap_err();
        assert_eq!((e.status(), e.code()), (403, codes::FOUR_EYES_REQUIRED));
        for s in [AdjustmentStatus::Approved, AdjustmentStatus::Rejected] {
            a.status = s;
            let e = a.decidable_by(bob).unwrap_err();
            assert_eq!((e.status(), e.code()), (409, codes::ADJUSTMENT_DECIDED));
            // a decided request answers decided even to its requester
            assert_eq!(
                a.decidable_by(alice).unwrap_err().code(),
                codes::ADJUSTMENT_DECIDED
            );
        }
        assert_eq!(a.idempotency_key(), format!("adjustment:{}", a.id));

        assert_eq!(reason("  why  ").as_deref(), Some("why"));
        assert_eq!(reason("   "), None);
        assert_eq!(reason(""), None);
        assert_eq!(
            reason(&"é".repeat(REASON_MAX)).map(|r| r.chars().count()),
            Some(REASON_MAX)
        );
        assert_eq!(reason(&"x".repeat(REASON_MAX + 1)), None);

        for s in [
            AdjustmentStatus::Pending,
            AdjustmentStatus::Approved,
            AdjustmentStatus::Rejected,
        ] {
            assert_eq!(AdjustmentStatus::parse(s.label()), s);
        }
    }
}
