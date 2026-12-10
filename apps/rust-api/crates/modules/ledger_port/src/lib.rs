//! `oxb_mod_ledger_port`: what other modules may use of the ledger module (LED-1..11, ENG-583):
//! the account key, the entry a module asks to post, and what posting returns. Money moves only
//! through `oxb_mod_ledger::Ledger` (`post`, `post_capturing`, `place_hold`, `release_hold`,
//! `capture_hold`), which a consumer reaches through the trait it declares in its own crate.

#![deny(missing_docs)]

use std::future::Future;
use std::pin::Pin;

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;

pub use oxb_kernel_money::Amount;
pub use uuid::Uuid;

/// The book of an account (LED-1): real money or paper trading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Book {
    /// Real money.
    Real,
    /// Paper trading.
    Paper,
}

/// The wallet an account belongs to (LED-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WalletType {
    /// Spot trading wallet.
    Spot,
    /// USDT-M perpetuals wallet.
    Futures,
    /// Binary options wallet.
    Binary,
    /// Funding wallet: deposits and withdrawals.
    Funding,
}

/// The sub-balance of a member's wallet (LED-1, LED-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SubBalance {
    /// Free to spend.
    Available,
    /// Held by an open hold (LED-10).
    Locked,
}

/// The side of a posting, and the normal side of an account (LED-1, LED-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    /// Left side.
    Debit,
    /// Right side.
    Credit,
}

/// The kind of a journal entry (LED-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A deposit credited.
    Deposit,
    /// A withdrawal debited.
    Withdrawal,
    /// A move between a member's wallets.
    Transfer,
    /// A matched trade settled.
    Trade,
    /// A fee charged.
    Fee,
    /// A binary options stake.
    BinaryStake,
    /// A binary options payout.
    BinaryPayout,
    /// A perpetual funding payment.
    Funding,
    /// A liquidation.
    Liquidation,
    /// An insurance fund movement.
    Insurance,
    /// A staff adjustment.
    Adjustment,
    /// A demo faucet top-up from `system:faucet` (FCT-11).
    Faucet,
}

/// Who owns an account (LED-1): a member, or a system account such as `fees` or
/// `hot_wallet:USDT`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Owner {
    /// A member, by user id.
    Member(Uuid),
    /// A system account by name.
    System(String),
}

/// What identifies one account (LED-1); the ledger finds or opens it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccountKey {
    /// Who owns the account.
    pub owner: Owner,
    /// The asset the account holds.
    pub asset_id: Uuid,
    /// Real or paper.
    pub book: Book,
    /// The wallet of the account.
    pub wallet_type: WalletType,
    /// Available or locked.
    pub sub_balance: SubBalance,
}

/// One posting of an entry to post (LED-2): `amount` in minor units, > 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPosting {
    /// The account posted to.
    pub account_id: Uuid,
    /// Debit or credit.
    pub side: Side,
    /// Minor units, > 0.
    pub amount: Amount,
}

/// An entry to post (LED-2, LED-3): ≥ 2 postings that balance per asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    /// Replays with the same key and payload write nothing (LED-20).
    pub idempotency_key: String,
    /// The kind of entry.
    pub kind: EntryKind,
    /// An opaque reference to the cause (an order, a withdrawal).
    pub reference: Option<String>,
    /// The entry this one reverses, if any.
    pub reverses_entry_id: Option<Uuid>,
    /// The postings, balanced per asset.
    pub postings: Vec<NewPosting>,
}

/// A stored entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostedEntry {
    /// The entry id.
    pub id: Uuid,
    /// When the entry was stored, in Unix milliseconds.
    pub created_at_unix_ms: i64,
    /// True when the idempotency key was already used with the same payload: this is the first
    /// entry and nothing new was written (LED-20).
    pub replayed: bool,
}

/// A hold to place (LED-10): `amount` moves from the member's `available` account of the wallet
/// to its `locked` account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewHold {
    /// The member whose funds are held.
    pub member_id: Uuid,
    /// The asset held.
    pub asset_id: Uuid,
    /// Real or paper.
    pub book: Book,
    /// The wallet of the hold.
    pub wallet_type: WalletType,
    /// Minor units moved to `locked`.
    pub amount: Amount,
    /// Replays with the same key write nothing (LED-20).
    pub idempotency_key: String,
    /// The kind of the placing entry.
    pub kind: EntryKind,
    /// An opaque reference to the cause.
    pub reference: Option<String>,
}

/// The state of a hold (LED-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldStatus {
    /// Placed and not closed.
    Open,
    /// Closed by returning the amount to `available`.
    Released,
    /// Closed by spending the amount.
    Captured,
}

/// A hold and the entry that closed it, if any (LED-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    /// The hold id.
    pub id: Uuid,
    /// The `available` account funds came from.
    pub available_account_id: Uuid,
    /// The `locked` account funds sit in.
    pub locked_account_id: Uuid,
    /// Minor units held.
    pub amount: Amount,
    /// Minor units entries have taken from the hold so far (LED-13); `amount − captured` stays
    /// locked while the hold is open.
    pub captured: Amount,
    /// Open, released or captured.
    pub status: HoldStatus,
    /// The entry that placed the hold.
    pub place_entry_id: Uuid,
    /// The entry that closed the hold, if any.
    pub close_entry_id: Option<Uuid>,
}

/// A part of an open hold an entry takes (LED-13): the entry debits the hold's `locked` account
/// by at least `amount`, and the hold keeps the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldCapture {
    /// The hold captured from.
    pub hold_id: Uuid,
    /// Minor units taken, > 0 and at most what the hold has left.
    pub amount: Amount,
}

/// A balance read (LED-5): the cached value of one account and its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Balance {
    /// The account read.
    pub account_id: Uuid,
    /// Cached balance in minor units.
    pub balance: Amount,
    /// Version of the cached value.
    pub version: i64,
}

/// Topic `ledger.reconciliationDrifted` (LED-50, LED-53): a reconciliation run recorded drift. The
/// staff alert; a listener reads the run's drift through the ledger, not from the payload.
pub const RECONCILIATION_DRIFTED: &str = "ledger.reconciliationDrifted";

/// The payload of `ledger.reconciliationDrifted`: ids, not entities (ENG-588). Delivery is at least
/// once.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationDrifted {
    /// The reconciliation run that recorded drift.
    pub run_id: Uuid,
}

/// An asset of the registry (WAL-2) as the ledger reads it: its id and ledger scale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRef {
    /// The asset id.
    pub id: Uuid,
    /// The asset code, such as `USDT`.
    pub code: String,
    /// Decimals of the asset's minor unit.
    pub scale: i16,
}

/// One account of a member with its cached balance (LED-1, LED-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberBalance {
    /// The account id.
    pub account_id: Uuid,
    /// The wallet the account belongs to.
    pub wallet_type: WalletType,
    /// Available or locked.
    pub sub_balance: SubBalance,
    /// Cached balance in minor units.
    pub balance: Amount,
}

/// The account of an engine posting (LED-13, LED-22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineAccount {
    /// The account of this key, opened on first use.
    Key(AccountKey),
    /// The `locked` account of the open hold with this reference; the posting is a debit and its
    /// amount is captured from the hold (LED-13).
    Hold(String),
    /// The account of `owner` and `sub_balance` in the asset, book and wallet of the open hold
    /// with reference `hold`.
    BesideHold {
        /// Reference of the open hold.
        hold: String,
        /// Owner of the account.
        owner: Owner,
        /// Sub-balance of the account.
        sub_balance: SubBalance,
    },
}

/// One posting an engine event asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnginePosting {
    /// The account.
    pub account: EngineAccount,
    /// Debit or credit.
    pub side: Side,
    /// Amount, positive.
    pub amount: Amount,
}

/// One entry an engine event asks for; the writer gives it its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineEntry {
    /// Kind of the entry.
    pub kind: EntryKind,
    /// Reference of the entry.
    pub reference: Option<String>,
    /// Its postings.
    pub postings: Vec<EnginePosting>,
}

/// What an engine event asks of the ledger; each takes the next key of the event (LED-22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineOp {
    /// Post this entry.
    Post(EngineEntry),
    /// Release what the open hold with this reference has left (LED-11, LED-13); none open → no-op.
    Release(String),
}

/// Turns one engine event into what it asks of the ledger (nothing for an event that moves no
/// money). Each engine supplies its own; it is pure, so a replay decodes the same operations.
pub trait EventDecoder: Send + Sync {
    /// The operations of the event `payload`, in order.
    ///
    /// # Errors
    /// An event that cannot be decoded: the writer stops (LED-22).
    fn ops(&self, payload: &[u8]) -> Result<Vec<EngineOp>, oxb_kernel_core::AppError>;
}

/// One entry as an account sees it (LED-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountFlow {
    /// The entry id.
    pub entry_id: Uuid,
    /// When the entry was stored.
    pub created_at: DateTime<Utc>,
    /// The stored label of the entry kind.
    pub kind: String,
    /// The reference of the entry.
    pub reference: Option<String>,
    /// What the entry changed the account's balance by, in minor units; 0 when the entry does
    /// not post to it.
    pub delta: i128,
    /// The sum of the entry's debits, in minor units.
    pub volume: i128,
}

/// Which entries [`AccountReader::flows`] lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowFilter {
    /// The entries that post to the account.
    Account,
    /// Every liquidation entry, whether or not it posts to the account.
    Liquidations,
}

/// What a read of [`AccountReader`] returns: a boxed future, so the trait is object safe without a
/// macro crate (a port depends on DTO crates only, ENG-583).
pub type Read<'a, T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'a>>;

/// Reads an account without opening it.
pub trait AccountReader: Send + Sync {
    /// The balance of the account of `key` in minor units; 0 before its first entry.
    fn balance<'a>(&'a self, key: &'a AccountKey) -> Read<'a, i128>;

    /// Up to `limit` entries, newest first, older than the `(created_at, entry_id)` of `after`.
    fn flows<'a>(
        &'a self,
        key: &'a AccountKey,
        filter: FlowFilter,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Read<'a, Vec<AccountFlow>>;

    /// Whether the member traded the asset at or after `since` (WAL-26): a `trade` entry posts to
    /// one of the member's real accounts of the asset. The entry that places an order's hold is
    /// of kind `trade` too and does not count, so an order that never fills is no trade.
    fn traded_since(&self, member: Uuid, asset_id: Uuid, since: DateTime<Utc>) -> Read<'_, bool>;
}
