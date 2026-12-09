//! `oxb_mod_ledger_port`: what other modules may use of the ledger module (LED-1..11, ENG-583):
//! the account key, the entry a module asks to post, and what posting returns. Money moves only
//! through `oxb_mod_ledger::Ledger` (`post`, `place_hold`, `release_hold`, `capture_hold`), which a
//! consumer reaches through the trait it declares in its own crate.

pub use oxb_kernel_money::Amount;
pub use uuid::Uuid;

/// The book of an account (LED-1): real money or paper trading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Book {
    Real,
    Paper,
}

/// The wallet an account belongs to (LED-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WalletType {
    Spot,
    Futures,
    Binary,
    Funding,
}

/// The sub-balance of a member's wallet (LED-1, LED-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SubBalance {
    Available,
    Locked,
}

/// The side of a posting, and the normal side of an account (LED-1, LED-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Debit,
    Credit,
}

/// The kind of a journal entry (LED-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    Deposit,
    Withdrawal,
    Transfer,
    Trade,
    Fee,
    BinaryStake,
    BinaryPayout,
    Funding,
    Liquidation,
    Insurance,
    Adjustment,
}

/// Who owns an account (LED-1): a member, or a system account such as `fees` or
/// `hot_wallet:USDT`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Owner {
    Member(Uuid),
    System(String),
}

/// What identifies one account (LED-1); the ledger finds or opens it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccountKey {
    pub owner: Owner,
    pub asset_id: Uuid,
    pub book: Book,
    pub wallet_type: WalletType,
    pub sub_balance: SubBalance,
}

/// One posting of an entry to post (LED-2): `amount` in minor units, > 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPosting {
    pub account_id: Uuid,
    pub side: Side,
    pub amount: Amount,
}

/// An entry to post (LED-2, LED-3): ≥ 2 postings that balance per asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    pub idempotency_key: String,
    pub kind: EntryKind,
    pub reference: Option<String>,
    pub reverses_entry_id: Option<Uuid>,
    pub postings: Vec<NewPosting>,
}

/// A stored entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostedEntry {
    pub id: Uuid,
    pub created_at_unix_ms: i64,
    /// True when the idempotency key was already used with the same payload: this is the first
    /// entry and nothing new was written (LED-20).
    pub replayed: bool,
}

/// A hold to place (LED-10): `amount` moves from the member's `available` account of the wallet
/// to its `locked` account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewHold {
    pub member_id: Uuid,
    pub asset_id: Uuid,
    pub book: Book,
    pub wallet_type: WalletType,
    pub amount: Amount,
    pub idempotency_key: String,
    pub kind: EntryKind,
    pub reference: Option<String>,
}

/// The state of a hold (LED-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldStatus {
    Open,
    Released,
    Captured,
}

/// A hold and the entry that closed it, if any (LED-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub id: Uuid,
    pub available_account_id: Uuid,
    pub locked_account_id: Uuid,
    pub amount: Amount,
    pub status: HoldStatus,
    pub place_entry_id: Uuid,
    pub close_entry_id: Option<Uuid>,
}

/// A balance read (LED-5): the cached value of one account and its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Balance {
    pub account_id: Uuid,
    pub balance: Amount,
    pub version: i64,
}

/// Topic `ledger.reconciliationDrifted` (LED-50, LED-53): a reconciliation run recorded drift. The
/// staff alert; a listener reads the run's drift through the ledger, not from the payload.
pub const RECONCILIATION_DRIFTED: &str = "ledger.reconciliationDrifted";

/// The payload of `ledger.reconciliationDrifted`: ids, not entities (ENG-483). Delivery is at least
/// once.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationDrifted {
    pub run_id: Uuid,
}
