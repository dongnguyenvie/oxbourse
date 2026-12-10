//! Entities and rules of the ledger module (no IO): conservation (LED-3), the balance arithmetic
//! (LED-5), the no-negative rule of member accounts (LED-6) and the SQL names of the enums.

pub mod adjustment;
pub mod errors;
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
    pub fn parse_wallet_type(s: &str) -> WalletType {
        match s {
            "futures" => WalletType::Futures,
            "binary" => WalletType::Binary,
            "funding" => WalletType::Funding,
            _ => WalletType::Spot,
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
            EntryKind::Faucet => "faucet",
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
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::many_single_char_names,
    reason = "a test module: it panics on a failed expectation"
)]
mod tests {
    use std::collections::HashMap;

    use proptest::prelude::*;

    use super::*;
    use oxb_mod_ledger_port::NewPosting;

    fn account(asset: Uuid, is_member: bool, normal: Side) -> AccountInfo {
        AccountInfo {
            id: Uuid::now_v7(),
            asset_id: asset,
            book: Book::Real,
            is_member,
            normal_side: normal,
        }
    }

    fn posting(a: &AccountInfo, side: Side, minor: i128) -> NewPosting {
        NewPosting {
            account_id: a.id,
            side,
            amount: Amount::from_minor(minor),
        }
    }

    fn entry(postings: Vec<NewPosting>) -> NewEntry {
        NewEntry {
            idempotency_key: "k".into(),
            kind: EntryKind::Transfer,
            reference: None,
            reverses_entry_id: None,
            postings,
        }
    }

    fn map(accounts: &[&AccountInfo]) -> HashMap<Uuid, AccountInfo> {
        accounts.iter().map(|a| (a.id, (*a).clone())).collect()
    }

    #[test]
    fn rules() {
        let (usdt, eth) = (Uuid::now_v7(), Uuid::now_v7());
        let m = account(usdt, true, Side::Credit);
        let hot = account(usdt, false, Side::Debit);
        let fees = account(usdt, false, Side::Credit);
        let m_eth = account(eth, true, Side::Credit);
        let accounts = map(&[&m, &hot, &fees, &m_eth]);

        // a deposit: debit the debit-normal hot wallet, credit the member; both balances rise
        let d = deltas(
            &entry(vec![
                posting(&hot, Side::Debit, 100),
                posting(&m, Side::Credit, 100),
            ]),
            &accounts,
        )
        .unwrap();
        assert_eq!(d[&hot.id], 100);
        assert_eq!(d[&m.id], 100);
        // deltas come back in account-id order (LED-21 lock order)
        let keys: Vec<_> = d.keys().copied().collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        assert_eq!(keys, sorted);

        // three postings that balance, one account twice nets out
        let d = deltas(
            &entry(vec![
                posting(&m, Side::Debit, 30),
                posting(&fees, Side::Credit, 10),
                posting(&m, Side::Credit, 20),
            ]),
            &accounts,
        )
        .unwrap();
        assert_eq!(d[&m.id], -10);
        assert_eq!(d[&fees.id], 10);

        // LED-3 refusals
        let unbalanced =
            |e: NewEntry| matches!(deltas(&e, &accounts), Err(LedgerError::Unbalanced(_)));
        assert!(
            unbalanced(entry(vec![posting(&m, Side::Credit, 1)])),
            "one posting"
        );
        assert!(unbalanced(entry(vec![])), "no posting");
        assert!(unbalanced(entry(vec![
            posting(&hot, Side::Debit, 100),
            posting(&m, Side::Credit, 99),
        ])));
        assert!(
            unbalanced(entry(vec![
                posting(&hot, Side::Debit, 0),
                posting(&m, Side::Credit, 0),
            ])),
            "zero amounts"
        );
        assert!(
            unbalanced(entry(vec![
                posting(&hot, Side::Debit, -5),
                posting(&m, Side::Credit, -5),
            ])),
            "negative amounts"
        );
        // balanced in total but not per asset
        assert!(
            unbalanced(entry(vec![
                posting(&m, Side::Debit, 5),
                posting(&m_eth, Side::Credit, 5),
            ])),
            "per asset"
        );
        // an unknown account is a caller bug
        let stranger = account(usdt, true, Side::Credit);
        assert_eq!(
            deltas(
                &entry(vec![
                    posting(&m, Side::Debit, 1),
                    posting(&stranger, Side::Credit, 1)
                ]),
                &accounts
            ),
            Err(LedgerError::UnknownAccount(stranger.id))
        );
        // i128 overflow is refused, not wrapped
        assert_eq!(
            deltas(
                &entry(vec![
                    posting(&hot, Side::Debit, i128::MAX),
                    posting(&hot, Side::Debit, i128::MAX),
                    posting(&m, Side::Credit, 1),
                ]),
                &accounts
            ),
            Err(LedgerError::Overflow)
        );

        // LED-6: a member account never goes below zero, a system account may
        assert_eq!(apply(&m, 10, -10), Ok(0));
        assert_eq!(
            apply(&m, 10, -11),
            Err(LedgerError::InsufficientFunds { account_id: m.id })
        );
        assert_eq!(apply(&hot, 0, -50), Ok(-50));
        assert_eq!(apply(&m, i128::MAX, 1), Err(LedgerError::Overflow));

        // normal sides (LED-12)
        assert_eq!(normal_side(&Owner::Member(Uuid::now_v7())), Side::Credit);
        assert_eq!(normal_side(&Owner::System("fees".into())), Side::Credit);
        assert_eq!(
            normal_side(&Owner::System("hot_wallet:USDT".into())),
            Side::Debit
        );
        assert_eq!(
            normal_side(&Owner::System("cold_wallet:ETH".into())),
            Side::Debit
        );

        // one book per entry (LED-22)
        let mut paper = account(usdt, true, Side::Credit);
        paper.book = Book::Paper;
        assert_eq!(entry_book(&map(&[&m, &hot])), Ok(Book::Real));
        assert!(matches!(
            entry_book(&map(&[&m, &paper])),
            Err(LedgerError::Unbalanced(_))
        ));

        // the problem codes
        let e: AppError = LedgerError::InsufficientFunds { account_id: m.id }.into();
        assert_eq!((e.status(), e.code()), (422, codes::INSUFFICIENT_FUNDS));
        let e: AppError = LedgerError::Unbalanced("x".into()).into();
        assert_eq!((e.status(), e.code()), (422, codes::LEDGER_UNBALANCED));
        let e: AppError = LedgerError::IdempotencyConflict.into();
        assert_eq!((e.status(), e.code()), (409, codes::IDEMPOTENCY_CONFLICT));
    }

    #[test]
    fn fingerprint_and_replay() {
        let usdt = Uuid::now_v7();
        let (a, b, c) = (
            account(usdt, true, Side::Credit),
            account(usdt, true, Side::Credit),
            account(usdt, false, Side::Credit),
        );
        let e = entry(vec![
            posting(&a, Side::Debit, 10),
            posting(&b, Side::Credit, 7),
            posting(&c, Side::Credit, 3),
        ]);
        let fp = fingerprint(&e);
        assert_eq!(fp.len(), 64);
        assert!(fp.bytes().all(|x| x.is_ascii_hexdigit()));
        // posting order does not matter, the key does not count
        let mut shuffled = e.clone();
        shuffled.postings.reverse();
        shuffled.idempotency_key = "other".into();
        assert_eq!(fingerprint(&shuffled), fp);
        // every part of the payload does
        let mut x = e.clone();
        x.kind = EntryKind::Fee;
        assert_ne!(fingerprint(&x), fp);
        let mut x = e.clone();
        x.reference = Some("r".into());
        assert_ne!(fingerprint(&x), fp);
        let mut x = e.clone();
        x.reverses_entry_id = Some(Uuid::now_v7());
        assert_ne!(fingerprint(&x), fp);
        let mut x = e.clone();
        x.postings[1].amount = Amount::from_minor(8);
        assert_ne!(fingerprint(&x), fp);
        let mut x = e;
        x.postings[0].side = Side::Credit;
        assert_ne!(fingerprint(&x), fp);

        assert_eq!(replay(&fp, &fp), Ok(()));
        assert_eq!(replay(&fp, "other"), Err(LedgerError::IdempotencyConflict));
    }

    #[test]
    fn sql_labels_round_trip() {
        for b in [Book::Real, Book::Paper] {
            assert_eq!(sql::parse_book(sql::book(b)), b);
        }
        for s in [Side::Debit, Side::Credit] {
            assert_eq!(sql::parse_side(sql::side(s)), s);
        }
        for s in [HoldStatus::Open, HoldStatus::Released, HoldStatus::Captured] {
            assert_eq!(sql::parse_hold_status(sql::hold_status(s)), s);
        }
    }

    proptest! {
        /// LED-3 / LED-51 at the rule level: a random entry whose postings balance per asset
        /// is accepted and its signed deltas sum to zero per asset; changing one amount makes
        /// it refused.
        #[test]
        fn balanced_entries_conserve(
            legs in prop::collection::vec((0usize..6, 1i128..1_000_000_000_000), 1..8),
            bump in 1i128..1000,
        ) {
            let assets = [Uuid::now_v7(), Uuid::now_v7()];
            let accts: Vec<AccountInfo> = (0..6)
                .map(|i| {
                    let normal = if i % 3 == 0 { Side::Debit } else { Side::Credit };
                    account(assets[i % 2], i % 3 != 2, normal)
                })
                .collect();
            let accounts = map(&accts.iter().collect::<Vec<_>>());
            // each leg moves `amount` from account i to the other account of the same asset
            let mut postings = Vec::new();
            for (i, amount) in &legs {
                let from = &accts[*i];
                let to = &accts[(*i + 2) % 6];
                postings.push(posting(from, Side::Debit, *amount));
                postings.push(posting(to, Side::Credit, *amount));
            }
            let e = entry(postings.clone());
            let d = deltas(&e, &accounts).unwrap();
            for asset in assets {
                // Σ (credit − debit) over the asset = Σ (+delta for credit-normal, −delta for debit-normal) = 0
                let net: i128 = d
                    .iter()
                    .filter(|(id, _)| accounts[id].asset_id == asset)
                    .map(|(id, v)| if accounts[id].normal_side == Side::Credit { *v } else { -*v })
                    .sum();
                prop_assert_eq!(net, 0);
            }
            let mut broken = postings;
            broken[0].amount = Amount::from_minor(broken[0].amount.minor() + bump);
            prop_assert!(matches!(deltas(&entry(broken), &accounts), Err(LedgerError::Unbalanced(_))));
        }
    }
}
