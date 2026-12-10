//! Reconciliation (LED-50, LED-53): the checks a run makes over the ledger, the drift it records
//! and the status it ends with. A run reads; it never corrects a balance.

use chrono::{DateTime, Utc};
use oxb_mod_ledger_port::{Book, Uuid, WalletType};

/// One ledger-internal check of a run (LED-53). The on-chain check (WAL-27) and the engine holds
/// check are added by their owners with their own labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Check {
    /// Per asset and book, Σ debits − Σ credits of every posting = 0.
    BookNet,
    /// Each cached `ledger_balances` row = the signed sum of its account's postings (LED-5).
    BalanceCache,
    /// Each member `locked` account's balance = Σ its open holds + its lock sources (LED-10).
    LockedHolds,
}

impl Check {
    /// Every check, in the order a run makes them.
    pub const ALL: [Check; 3] = [Check::BookNet, Check::BalanceCache, Check::LockedHolds];

    /// The `ledger_reconciliation_drifts.check` label, also the `check` label of the metric.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Check::BookNet => "book_net",
            Check::BalanceCache => "balance_cache",
            Check::LockedHolds => "locked_holds",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Check> {
        Check::ALL.into_iter().find(|c| c.label() == s)
    }
}

/// What a lock source other than holds keeps in one member `locked` account (LED-10, LED-53):
/// the futures position margin (FUT-25) is one. The account is the member's `locked` of
/// `asset_id`, `book` and `wallet_type`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLock {
    pub member: Uuid,
    pub asset_id: Uuid,
    pub book: Book,
    pub wallet_type: WalletType,
    /// Minor units.
    pub amount: i128,
}

/// Who started a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// The hourly schedule.
    Schedule,
    /// A staff member, from the admin console.
    Staff,
}

impl Trigger {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Trigger::Schedule => "schedule",
            Trigger::Staff => "staff",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Trigger {
        if s == "staff" {
            Trigger::Staff
        } else {
            Trigger::Schedule
        }
    }
}

/// Where a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    Queued,
    Running,
    /// Every check matched.
    Ok,
    /// At least one drift was recorded.
    Drift,
    /// A check could not run (database error); the next run tries again.
    Failed,
}

impl RunStatus {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            RunStatus::Queued => "queued",
            RunStatus::Running => "running",
            RunStatus::Ok => "ok",
            RunStatus::Drift => "drift",
            RunStatus::Failed => "failed",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> RunStatus {
        match s {
            "running" => RunStatus::Running,
            "ok" => RunStatus::Ok,
            "drift" => RunStatus::Drift,
            "failed" => RunStatus::Failed,
            _ => RunStatus::Queued,
        }
    }

    /// The status a finished run ends with.
    #[must_use]
    pub fn of(drifts: &[Drift]) -> RunStatus {
        if drifts.is_empty() {
            RunStatus::Ok
        } else {
            RunStatus::Drift
        }
    }
}

/// One mismatch: `drift = actual − expected`, never 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drift {
    pub check: Check,
    pub asset_id: Uuid,
    pub book: Book,
    /// The account, for a per-account check; `None` for [`Check::BookNet`].
    pub account_id: Option<Uuid>,
    pub expected: i128,
    pub actual: i128,
}

impl Drift {
    /// `actual − expected`; saturates instead of overflowing on a corrupt row.
    #[must_use]
    pub fn drift(&self) -> i128 {
        self.actual.saturating_sub(self.expected)
    }
}

/// The absolute drift per (check, asset, book), summed: the value of the
/// `oxb_ledger_reconciliation_drift` series (LED-50).
#[must_use]
pub fn totals(drifts: &[Drift]) -> Vec<(Check, Uuid, Book, u128)> {
    let mut out: std::collections::BTreeMap<(Check, Uuid, Book), u128> =
        std::collections::BTreeMap::new();
    for d in drifts {
        let v = out.entry((d.check, d.asset_id, d.book)).or_insert(0);
        *v = v.saturating_add(d.drift().unsigned_abs());
    }
    out.into_iter().map(|((c, a, b), v)| (c, a, b, v)).collect()
}

/// A recorded run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: Uuid,
    pub trigger: Trigger,
    pub requested_by: Option<Uuid>,
    pub status: RunStatus,
    pub drift_count: i32,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drift(check: Check, asset: Uuid, book: Book, expected: i128, actual: i128) -> Drift {
        Drift {
            check,
            asset_id: asset,
            book,
            account_id: None,
            expected,
            actual,
        }
    }

    #[test]
    fn totals_and_status() {
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        let drifts = vec![
            drift(Check::BalanceCache, a, Book::Real, 10, 3),
            drift(Check::BalanceCache, a, Book::Real, 0, 5),
            drift(Check::BalanceCache, a, Book::Paper, 1, 2),
            drift(Check::BookNet, b, Book::Real, 100, 90),
            drift(Check::LockedHolds, a, Book::Real, i128::MIN, i128::MAX),
        ];
        assert_eq!(drifts[0].drift(), -7);
        assert_eq!(drifts[1].drift(), 5);
        assert_eq!(drifts[4].drift(), i128::MAX, "saturates");
        let t = totals(&drifts);
        assert!(
            t.contains(&(Check::BalanceCache, a, Book::Real, 12)),
            "|−7| + |5|"
        );
        assert!(t.contains(&(Check::BalanceCache, a, Book::Paper, 1)));
        assert!(t.contains(&(Check::BookNet, b, Book::Real, 10)));
        assert!(t.contains(&(Check::LockedHolds, a, Book::Real, i128::MAX.unsigned_abs())));
        assert_eq!(t.len(), 4);
        assert_eq!(totals(&[]), vec![]);

        assert_eq!(RunStatus::of(&[]), RunStatus::Ok);
        assert_eq!(RunStatus::of(&drifts), RunStatus::Drift);
    }

    #[test]
    fn labels_round_trip() {
        for c in Check::ALL {
            assert_eq!(Check::parse(c.label()), Some(c));
        }
        assert_eq!(Check::parse("chain"), None);
        for t in [Trigger::Schedule, Trigger::Staff] {
            assert_eq!(Trigger::parse(t.label()), t);
        }
        for s in [
            RunStatus::Queued,
            RunStatus::Running,
            RunStatus::Ok,
            RunStatus::Drift,
            RunStatus::Failed,
        ] {
            assert_eq!(RunStatus::parse(s.label()), s);
        }
    }
}
