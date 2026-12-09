//! Entities and rules of the ledger module (no IO): conservation (LED-3), the balance arithmetic
//! (LED-5), the no-negative rule of member accounts (LED-6) and the SQL names of the enums.

pub mod adjustment;
pub mod jobs;
pub mod reconcile;

use std::collections::{BTreeMap, HashMap};
use std::hash::BuildHasher;

use oxb_kernel_core::{AppError, codes};
use oxb_mod_ledger_port::{
    Amount, Book, EntryKind, HoldStatus, NewEntry, Owner, Side, SubBalance, Uuid, WalletType,
};

/// Why an entry is refused before it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerError {
    /// LED-3: fewer than 2 postings, an amount ≤ 0, or debits ≠ credits for an asset.
    Unbalanced(String),
    /// LED-6: the entry would make this member account negative.
    InsufficientFunds { account_id: Uuid },
    /// A posting names an account that does not exist: a caller bug.
    UnknownAccount(Uuid),
    /// An amount outside `numeric(39,0)` / `i128`.
    Overflow,
    /// LED-20: the key was used before with a different payload.
    IdempotencyConflict,
}

impl From<LedgerError> for AppError {
    fn from(e: LedgerError) -> Self {
        match e {
            LedgerError::Unbalanced(why) => AppError::new(422, codes::LEDGER_UNBALANCED, why),
            LedgerError::InsufficientFunds { account_id } => {
                AppError::new(422, codes::INSUFFICIENT_FUNDS, "insufficient funds")
                    .with_extra("accountId", account_id.to_string())
            }
            LedgerError::UnknownAccount(id) => {
                AppError::internal(format!("ledger account {id} does not exist"))
            }
            LedgerError::Overflow => AppError::internal("ledger amount overflow"),
            LedgerError::IdempotencyConflict => AppError::conflict(
                codes::IDEMPOTENCY_CONFLICT,
                "idempotency key already used with a different payload",
            ),
        }
    }
}

/// What the rules need of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInfo {
    pub id: Uuid,
    pub asset_id: Uuid,
    pub book: Book,
    pub is_member: bool,
    pub normal_side: Side,
}

/// The normal side of a new account (LED-1, LED-5): a member's balance and most system accounts
/// are what the exchange owes (credit-normal); the wallets that mirror chain holdings are what it
/// has (debit-normal).
#[must_use]
pub fn normal_side(owner: &Owner) -> Side {
    match owner {
        Owner::Member(_) => Side::Credit,
        Owner::System(name) => {
            if name.starts_with("hot_wallet") || name.starts_with("cold_wallet") {
                Side::Debit
            } else {
                Side::Credit
            }
        }
    }
}

/// The change one posting makes to its account's balance (LED-5): + on the normal side.
#[must_use]
pub fn signed(normal: Side, side: Side, amount: Amount) -> i128 {
    if side == normal {
        amount.minor()
    } else {
        -amount.minor()
    }
}

/// Checks the entry against LED-3 and returns the balance change per account, in account-id order
/// (LED-21 locks in that order).
///
/// # Errors
/// [`LedgerError::Unbalanced`], [`LedgerError::UnknownAccount`], [`LedgerError::Overflow`].
pub fn deltas<S: BuildHasher>(
    entry: &NewEntry,
    accounts: &HashMap<Uuid, AccountInfo, S>,
) -> Result<BTreeMap<Uuid, i128>, LedgerError> {
    if entry.postings.len() < 2 {
        return Err(LedgerError::Unbalanced(
            "an entry has at least 2 postings".into(),
        ));
    }
    let mut net: HashMap<Uuid, i128> = HashMap::new();
    let mut out: BTreeMap<Uuid, i128> = BTreeMap::new();
    for p in &entry.postings {
        if p.amount.minor() <= 0 {
            return Err(LedgerError::Unbalanced("a posting amount is > 0".into()));
        }
        let account = accounts
            .get(&p.account_id)
            .ok_or(LedgerError::UnknownAccount(p.account_id))?;
        let debit = if p.side == Side::Debit {
            p.amount.minor()
        } else {
            -p.amount.minor()
        };
        let n = net.entry(account.asset_id).or_insert(0);
        *n = n.checked_add(debit).ok_or(LedgerError::Overflow)?;
        let d = out.entry(p.account_id).or_insert(0);
        *d = d
            .checked_add(signed(account.normal_side, p.side, p.amount))
            .ok_or(LedgerError::Overflow)?;
    }
    if net.values().any(|v| *v != 0) {
        return Err(LedgerError::Unbalanced(
            "debits and credits differ for an asset".into(),
        ));
    }
    Ok(out)
}

/// The one book of an entry's accounts (LED-20: keys are unique per book); an entry that mixes
/// books is refused.
///
/// # Errors
/// [`LedgerError::Unbalanced`] when the accounts are in more than one book.
pub fn entry_book<S: BuildHasher>(
    accounts: &HashMap<Uuid, AccountInfo, S>,
) -> Result<Book, LedgerError> {
    let mut books = accounts.values().map(|a| a.book);
    let first = books
        .next()
        .ok_or_else(|| LedgerError::Unbalanced("an entry has at least 2 postings".into()))?;
    if books.any(|b| b != first) {
        return Err(LedgerError::Unbalanced(
            "an entry's accounts are in one book".into(),
        ));
    }
    Ok(first)
}

/// The fingerprint of an entry's payload (LED-20): SHA-256 (hex) of its kind, reference, reversed
/// entry and postings in a canonical order, so a repeat compares by value and not by key alone.
#[must_use]
pub fn fingerprint(entry: &NewEntry) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;
    let mut postings: Vec<String> = entry
        .postings
        .iter()
        .map(|p| {
            format!(
                "{}:{}:{}",
                p.account_id,
                sql::side(p.side),
                p.amount.minor()
            )
        })
        .collect();
    postings.sort_unstable();
    let canonical = format!(
        "v1|{}|{}|{}|{}",
        sql::kind(entry.kind),
        entry.reference.as_deref().unwrap_or(""),
        entry
            .reverses_entry_id
            .map(|id| id.to_string())
            .unwrap_or_default(),
        postings.join(";"),
    );
    let digest = Sha256::digest(canonical.as_bytes());
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// A repeat of a key (LED-20): the same fingerprint returns the first entry, another one is a
/// conflict.
///
/// # Errors
/// [`LedgerError::IdempotencyConflict`].
pub fn replay(first_fingerprint: &str, fingerprint: &str) -> Result<(), LedgerError> {
    if first_fingerprint == fingerprint {
        Ok(())
    } else {
        Err(LedgerError::IdempotencyConflict)
    }
}

/// The balance after a change; a member account below zero is refused (LED-6), a system account
/// may go negative.
///
/// # Errors
/// [`LedgerError::InsufficientFunds`], [`LedgerError::Overflow`].
pub fn apply(account: &AccountInfo, balance: i128, delta: i128) -> Result<i128, LedgerError> {
    let next = balance.checked_add(delta).ok_or(LedgerError::Overflow)?;
    if account.is_member && next < 0 {
        return Err(LedgerError::InsufficientFunds {
            account_id: account.id,
        });
    }
    Ok(next)
}

/// The Postgres enum labels (`ledger_*` types of the OXB-3.1 migration).
pub mod sql {
    use super::{Book, EntryKind, HoldStatus, Side, SubBalance, WalletType};

    #[must_use]
    pub fn book(b: Book) -> &'static str {
        match b {
            Book::Real => "real",
            Book::Paper => "paper",
        }
    }

    #[must_use]
    pub fn parse_book(s: &str) -> Book {
        if s == "paper" {
            Book::Paper
        } else {
            Book::Real
        }
    }

    #[must_use]
    pub fn wallet_type(w: WalletType) -> &'static str {
        match w {
            WalletType::Spot => "spot",
            WalletType::Futures => "futures",
            WalletType::Binary => "binary",
            WalletType::Funding => "funding",
        }
    }

    #[must_use]
    pub fn sub_balance(s: SubBalance) -> &'static str {
        match s {
            SubBalance::Available => "available",
            SubBalance::Locked => "locked",
        }
    }

    #[must_use]
    pub fn side(s: Side) -> &'static str {
        match s {
            Side::Debit => "debit",
            Side::Credit => "credit",
        }
    }

    #[must_use]
    pub fn parse_side(s: &str) -> Side {
        if s == "debit" {
            Side::Debit
        } else {
            Side::Credit
        }
    }

    #[must_use]
    pub fn parse_wallet_type(s: &str) -> WalletType {
        match s {
            "spot" => WalletType::Spot,
            "futures" => WalletType::Futures,
            "binary" => WalletType::Binary,
            _ => WalletType::Funding,
        }
    }

    #[must_use]
    pub fn parse_sub_balance(s: &str) -> SubBalance {
        if s == "locked" {
            SubBalance::Locked
        } else {
            SubBalance::Available
        }
    }

    #[must_use]
    pub fn kind(k: EntryKind) -> &'static str {
        match k {
            EntryKind::Deposit => "deposit",
            EntryKind::Withdrawal => "withdrawal",
            EntryKind::Transfer => "transfer",
            EntryKind::Trade => "trade",
            EntryKind::Fee => "fee",
            EntryKind::BinaryStake => "binary_stake",
            EntryKind::BinaryPayout => "binary_payout",
            EntryKind::Funding => "funding",
            EntryKind::Liquidation => "liquidation",
            EntryKind::Insurance => "insurance",
            EntryKind::Adjustment => "adjustment",
        }
    }

    #[must_use]
    pub fn hold_status(s: HoldStatus) -> &'static str {
        match s {
            HoldStatus::Open => "open",
            HoldStatus::Released => "released",
            HoldStatus::Captured => "captured",
        }
    }

    #[must_use]
    pub fn parse_hold_status(s: &str) -> HoldStatus {
        match s {
            "released" => HoldStatus::Released,
            "captured" => HoldStatus::Captured,
            _ => HoldStatus::Open,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: deltas refuses unbalanced entries and apply refuses negative member balances"]
    fn rules() {}
}
