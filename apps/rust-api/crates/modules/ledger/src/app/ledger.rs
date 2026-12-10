//! [`Ledger`]: the one way money moves (LED-1..11, LED-21). Every method joins the caller's
//! transaction, so a module's own writes and its ledger entry commit together.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use oxb_kernel_core::{AppError, Clock, ids};
use oxb_kernel_db::{Conn, Tx};
use oxb_mod_ledger_port::{
    AccountKey, Amount, Balance, Book, EntryKind, Hold, HoldCapture, HoldStatus, MemberBalance,
    NewEntry, NewHold, NewPosting, Owner, PostedEntry, Side, SubBalance, Uuid,
};

use crate::domain::{self, LedgerError, sql};
use crate::infra::{self, EntryRow, EntryRows, KeyUse, PostingRows};

/// One `transfer` of [`Ledger::transfer_many`]: `amount` minor units from `from` to `to` (same
/// asset), keyed `key` (LED-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTransfer {
    pub from: AccountKey,
    pub to: AccountKey,
    pub amount: i128,
    pub key: String,
}

/// One `transfer` entry of `amount` from account `from` to account `to`, keyed `key` (LED-20).
fn transfer_entry(from: Uuid, to: Uuid, amount: i128, key: &str) -> NewEntry {
    let amount = Amount::from_minor(amount);
    NewEntry {
        idempotency_key: key.to_owned(),
        kind: EntryKind::Transfer,
        reference: Some(key.to_owned()),
        reverses_entry_id: None,
        postings: vec![
            NewPosting {
                account_id: from,
                side: Side::Debit,
                amount,
            },
            NewPosting {
                account_id: to,
                side: Side::Credit,
                amount,
            },
        ],
    }
}

/// Posts entries and manages holds on the caller's transaction.
pub struct Ledger {
    clock: Arc<dyn Clock>,
}

impl Ledger {
    /// The ledger on the shared clock.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }

    /// The account of `key`, opened (with a zero balance) the first time (LED-1).
    ///
    /// # Errors
    /// A database error.
    pub async fn account(&self, tx: &mut Tx<'_>, key: &AccountKey) -> Result<Uuid, AppError> {
        let side = sql::side(domain::normal_side(&key.owner));
        Ok(infra::find_or_open_account(tx, key, ids::new(), side, self.clock.now()).await?)
    }

    /// The accounts of `keys`, in order, opening the ones not opened yet (LED-1): one statement
    /// finds those that exist, so a batch of known accounts costs one round trip.
    ///
    /// # Errors
    /// A database error.
    pub async fn accounts_of(
        &self,
        tx: &mut Tx<'_>,
        keys: &[AccountKey],
    ) -> Result<Vec<Uuid>, AppError> {
        let found = infra::find_accounts(tx.conn(), keys).await?;
        let mut ids = Vec::with_capacity(keys.len());
        for (key, found) in keys.iter().zip(found) {
            ids.push(match found {
                Some((id, _)) => id,
                None => self.account(tx, key).await?,
            });
        }
        Ok(ids)
    }

    /// The cached balance of each of `keys` (LED-5), in order, in one statement; 0 for an account
    /// not opened yet. It opens nothing, so it never waits on an account another transaction is
    /// opening.
    ///
    /// # Errors
    /// A database error.
    pub async fn balances_of(
        &self,
        conn: Conn<'_>,
        keys: &[AccountKey],
    ) -> Result<Vec<i128>, AppError> {
        Ok(infra::find_accounts(conn, keys)
            .await?
            .into_iter()
            .map(|f| f.map_or(0, |(_, b)| b.minor()))
            .collect())
    }

    /// Posts one `transfer` entry per item of `transfers` on the caller's transaction (LED-20,
    /// LED-21): debit the `from` account, credit the `to` account, keyed and referenced by the
    /// item's key. Their accounts are found (or opened) in one statement and the entries posted
    /// at once ([`Ledger::post_many`]). The ledger owns this posting rule; a caller names only the
    /// two accounts, the amount and the key (ENG-580).
    ///
    /// # Errors
    /// As [`Ledger::post_many`].
    pub async fn transfer_many(
        &self,
        tx: &mut Tx<'_>,
        transfers: &[NewTransfer],
    ) -> Result<(), AppError> {
        if transfers.is_empty() {
            return Ok(());
        }
        let keys: Vec<AccountKey> = transfers
            .iter()
            .flat_map(|t| [t.from.clone(), t.to.clone()])
            .collect();
        let accounts = self.accounts_of(tx, &keys).await?;
        let entries: Vec<NewEntry> = transfers
            .iter()
            .zip(accounts.as_chunks::<2>().0)
            .map(|(t, [from, to])| transfer_entry(*from, *to, t.amount, &t.key))
            .collect();
        self.post_many(tx, &entries).await?;
        Ok(())
    }

    /// The cached balances of `accounts` (LED-5), O(1) each.
    ///
    /// # Errors
    /// A database error.
    pub async fn balances(
        &self,
        conn: Conn<'_>,
        accounts: &[Uuid],
    ) -> Result<Vec<Balance>, AppError> {
        Ok(infra::balances(conn, accounts).await?)
    }

    /// What the exchange owes in an asset on the real book (WAL-27): Σ the cached balances of its
    /// credit-normal accounts (members' available and locked, system liabilities), minor units.
    ///
    /// # Errors
    /// A database error.
    pub async fn liabilities(&self, conn: Conn<'_>, asset_id: Uuid) -> Result<Amount, AppError> {
        let sum = infra::real_liabilities(conn, asset_id).await?;
        sum.parse::<Amount>()
            .map_err(|_| AppError::internal("liabilities out of range"))
    }

    /// Posts one entry: checks conservation (LED-3), locks the balance rows in account-id order
    /// (LED-21), refuses a member account going negative (LED-6), writes the entry and its
    /// postings and updates each cached balance with its version (LED-5).
    ///
    /// Idempotent per book (LED-20): a key used before with the same payload returns the first
    /// entry (`replayed`) and writes nothing; with another payload → `IDEMPOTENCY_CONFLICT`.
    ///
    /// # Errors
    /// `LEDGER_UNBALANCED`, `INSUFFICIENT_FUNDS`, `IDEMPOTENCY_CONFLICT`,
    /// `RESOURCE_VERSION_CONFLICT`, a database error.
    pub async fn post(&self, tx: &mut Tx<'_>, entry: &NewEntry) -> Result<PostedEntry, AppError> {
        let mut ids_in: Vec<Uuid> = entry.postings.iter().map(|p| p.account_id).collect();
        ids_in.sort_unstable();
        ids_in.dedup();
        let accounts: HashMap<Uuid, domain::AccountInfo> = infra::accounts(tx, &ids_in)
            .await?
            .into_iter()
            .map(|a| (a.id, a))
            .collect();
        let deltas = domain::deltas(entry, &accounts)?;
        let book = domain::entry_book(&accounts)?;
        let fingerprint = domain::fingerprint(entry);
        if let Some(first) = infra::find_key(tx, book, &entry.idempotency_key).await? {
            return replayed(&first, &fingerprint);
        }

        let locked = infra::lock_balances(tx, &ids_in).await?;
        // A concurrent post of the same key may have committed while this one waited on the
        // locks: look again before the funds check, so the repeat replays (LED-20) instead of
        // seeing the balance the first one spent (`INSUFFICIENT_FUNDS`).
        if let Some(first) = infra::find_key(tx, book, &entry.idempotency_key).await? {
            return replayed(&first, &fingerprint);
        }
        let now = self.clock.now();
        let mut next = Vec::with_capacity(locked.len());
        for b in &locked {
            let account = accounts
                .get(&b.account_id)
                .ok_or(LedgerError::UnknownAccount(b.account_id))?;
            let delta = deltas.get(&b.account_id).copied().unwrap_or(0);
            next.push((b, domain::apply(account, b.balance.minor(), delta)?));
        }
        if next.len() != ids_in.len() {
            return Err(AppError::internal("ledger account without a balance row"));
        }

        let id = ids::new();
        // A concurrent post of the same key waited on the balance locks; the key's primary key
        // settles who wrote first (LED-20).
        let claim = KeyUse {
            fingerprint,
            entry_id: id,
            entry_created_at: now,
        };
        if let Some(first) = infra::claim_key(tx, book, &entry.idempotency_key, &claim).await? {
            return replayed(&first, &claim.fingerprint);
        }
        let mut rows = PostingRows::default();
        for p in &entry.postings {
            let account = accounts
                .get(&p.account_id)
                .ok_or(LedgerError::UnknownAccount(p.account_id))?;
            rows.ids.push(ids::new());
            rows.accounts.push(p.account_id);
            rows.assets.push(account.asset_id);
            rows.sides.push(sql::side(p.side).to_owned());
            rows.amounts.push(p.amount.to_string());
        }
        let row = EntryRow {
            id,
            idempotency_key: &entry.idempotency_key,
            kind: sql::kind(entry.kind),
            reference: entry.reference.as_deref(),
            reverses_entry_id: entry.reverses_entry_id,
            created_at: now,
        };
        infra::insert_entry(tx, &row, &rows).await?;
        for (b, balance) in next {
            if !infra::set_balance(tx, b.account_id, balance, b.version, now).await? {
                return Err(crate::domain::errors::balance_moved());
            }
        }
        Ok(PostedEntry {
            id,
            created_at_unix_ms: now.timestamp_millis(),
            replayed: false,
        })
    }

    /// Posts `entries` on the caller's transaction as [`Ledger::post`] would post each in turn,
    /// in a few statements whatever their number (LED-21, the batch path of the ledger writer):
    /// each entry checked (LED-3), the balance rows of them all locked once, up front, in the global
    /// lock order of LED-21 (account-id order; it takes no hold),
    /// each change applied in entry order (LED-6), then the entries, their postings, their keys
    /// and the balances written at once. Keys are per book (LED-20): an entry whose key was used
    /// before with the same payload is `replayed` and writes nothing, another payload is
    /// `IDEMPOTENCY_CONFLICT`. Entries sharing a key, or of several books, are posted one by one.
    ///
    /// # Errors
    /// As [`Ledger::post`]; a key claimed by another transaction meanwhile is
    /// `RESOURCE_VERSION_CONFLICT` (the caller's transaction rolls back and its retry replays).
    pub async fn post_many(
        &self,
        tx: &mut Tx<'_>,
        entries: &[NewEntry],
    ) -> Result<Vec<PostedEntry>, AppError> {
        let mut keys = HashSet::new();
        let distinct = entries.iter().all(|e| keys.insert(&e.idempotency_key));
        let mut ids_in: Vec<Uuid> = entries
            .iter()
            .flat_map(|e| e.postings.iter().map(|p| p.account_id))
            .collect();
        ids_in.sort_unstable();
        ids_in.dedup();
        let accounts: HashMap<Uuid, domain::AccountInfo> = infra::accounts(tx, &ids_in)
            .await?
            .into_iter()
            .map(|a| (a.id, a))
            .collect();
        let book = domain::entry_book(&accounts);
        let (true, Ok(book), 2..) = (distinct, book, entries.len()) else {
            // one by one, but under the global lock order (LED-21): every balance row any entry
            // touches is locked first, in account-id order, so the posts below only take rows the
            // transaction already holds
            if entries.len() > 1 {
                infra::lock_balances(tx, &ids_in).await?;
            }
            let mut out = Vec::with_capacity(entries.len());
            for entry in entries {
                out.push(self.post(tx, entry).await?);
            }
            return Ok(out);
        };
        let mut checked = Vec::with_capacity(entries.len());
        for entry in entries {
            checked.push((
                domain::deltas(entry, &accounts)?,
                domain::fingerprint(entry),
            ));
        }
        let keys: Vec<String> = entries.iter().map(|e| e.idempotency_key.clone()).collect();
        let firsts: HashMap<String, KeyUse> = infra::find_keys(tx, book, &keys)
            .await?
            .into_iter()
            .collect();
        let mut out: Vec<Option<PostedEntry>> = vec![None; entries.len()];
        for (i, entry) in entries.iter().enumerate() {
            if let Some(first) = firsts.get(&entry.idempotency_key) {
                out[i] = Some(replayed(first, &checked[i].1)?);
            }
        }
        let fresh: Vec<usize> = (0..entries.len()).filter(|i| out[*i].is_none()).collect();
        if !fresh.is_empty() {
            let posted = self
                .write_many(tx, book, entries, &checked, &accounts, &fresh)
                .await?;
            for (i, p) in fresh.into_iter().zip(posted) {
                out[i] = Some(p);
            }
        }
        out.into_iter()
            .map(|p| p.ok_or_else(|| AppError::internal("an entry of the batch was not posted")))
            .collect()
    }

    /// The writes of [`Ledger::post_many`] for the entries `fresh` (indexes into `entries`).
    async fn write_many(
        &self,
        tx: &mut Tx<'_>,
        book: oxb_mod_ledger_port::Book,
        entries: &[NewEntry],
        checked: &[(std::collections::BTreeMap<Uuid, i128>, String)],
        accounts: &HashMap<Uuid, domain::AccountInfo>,
        fresh: &[usize],
    ) -> Result<Vec<PostedEntry>, AppError> {
        let mut ids_in: Vec<Uuid> = fresh
            .iter()
            .flat_map(|i| checked[*i].0.keys().copied())
            .collect();
        ids_in.sort_unstable();
        ids_in.dedup();
        let locked = infra::lock_balances(tx, &ids_in).await?;
        if locked.len() != ids_in.len() {
            return Err(AppError::internal("ledger account without a balance row"));
        }
        let mut running: HashMap<Uuid, i128> = locked
            .iter()
            .map(|b| (b.account_id, b.balance.minor()))
            .collect();
        for i in fresh {
            for (account_id, delta) in &checked[*i].0 {
                let account = accounts
                    .get(account_id)
                    .ok_or(LedgerError::UnknownAccount(*account_id))?;
                let slot = running
                    .get_mut(account_id)
                    .ok_or(LedgerError::UnknownAccount(*account_id))?;
                *slot = domain::apply(account, *slot, *delta)?;
            }
        }
        let now = self.clock.now();
        let entry_ids: Vec<Uuid> = fresh.iter().map(|_| ids::new()).collect();
        let keys: Vec<String> = fresh
            .iter()
            .map(|i| entries[*i].idempotency_key.clone())
            .collect();
        let fingerprints: Vec<String> = fresh.iter().map(|i| checked[*i].1.clone()).collect();
        // a concurrent post of one of the keys waited on the balance locks; the keys' primary key
        // settles who wrote first (LED-20)
        let claimed = infra::claim_keys(tx, book, &keys, &fingerprints, &entry_ids, now).await?;
        if claimed != fresh.len() {
            return Err(crate::domain::errors::batch_key_taken());
        }
        let mut rows = EntryRows::default();
        let mut postings = PostingRows::default();
        let mut posting_entries = Vec::new();
        for (i, entry_id) in fresh.iter().zip(&entry_ids) {
            let entry = &entries[*i];
            rows.ids.push(*entry_id);
            rows.keys.push(entry.idempotency_key.clone());
            rows.kinds.push(sql::kind(entry.kind));
            rows.references.push(entry.reference.clone());
            rows.reverses.push(entry.reverses_entry_id);
            for p in &entry.postings {
                let account = accounts
                    .get(&p.account_id)
                    .ok_or(LedgerError::UnknownAccount(p.account_id))?;
                postings.ids.push(ids::new());
                postings.accounts.push(p.account_id);
                postings.assets.push(account.asset_id);
                postings.sides.push(sql::side(p.side).to_owned());
                postings.amounts.push(p.amount.to_string());
                posting_entries.push(*entry_id);
            }
        }
        infra::insert_entries(tx, &rows, &postings, &posting_entries, now).await?;
        let balances: Vec<(Uuid, i128, i64)> = locked
            .iter()
            .filter_map(|b| {
                running
                    .get(&b.account_id)
                    .map(|balance| (b.account_id, *balance, b.version))
            })
            .collect();
        let moved = infra::set_balances(tx, &balances, now).await?;
        if usize::try_from(moved).ok() != Some(balances.len()) {
            return Err(crate::domain::errors::balance_moved());
        }
        Ok(entry_ids
            .into_iter()
            .map(|id| PostedEntry {
                id,
                created_at_unix_ms: now.timestamp_millis(),
                replayed: false,
            })
            .collect())
    }

    /// Posts `entry` and takes each part of `captures` from its open hold (LED-13): the entry
    /// debits each hold's `locked` account by at least the parts taken from it, a part is > 0 and at
    /// most what the hold has left, and a hold with nothing left closes `captured` with this entry.
    /// A replayed entry (LED-20) changes no hold.
    ///
    /// # Errors
    /// As [`Ledger::post`]; an unknown or closed hold, a part above what is left or not covered by
    /// the entry's debits is a caller bug (internal error).
    pub async fn post_capturing(
        &self,
        tx: &mut Tx<'_>,
        entry: &NewEntry,
        captures: &[HoldCapture],
    ) -> Result<PostedEntry, AppError> {
        let mut holds: Vec<(Hold, i128)> = Vec::with_capacity(captures.len());
        for c in captures {
            if c.amount.minor() <= 0 {
                return Err(AppError::internal("a hold capture is > 0"));
            }
            if let Some((_, part)) = holds.iter_mut().find(|(h, _)| h.id == c.hold_id) {
                *part = part
                    .checked_add(c.amount.minor())
                    .ok_or(LedgerError::Overflow)?;
                continue;
            }
            let hold = infra::lock_hold(tx, c.hold_id)
                .await?
                .filter(|h| h.status == HoldStatus::Open)
                .ok_or_else(|| AppError::internal(format!("hold {} is not open", c.hold_id)))?;
            holds.push((hold, c.amount.minor()));
        }
        let mut debited: HashMap<Uuid, i128> = HashMap::new();
        for p in entry.postings.iter().filter(|p| p.side == Side::Debit) {
            let d = debited.entry(p.account_id).or_insert(0);
            *d = d
                .checked_add(p.amount.minor())
                .ok_or(LedgerError::Overflow)?;
        }
        for (hold, part) in &holds {
            let left = hold.amount.minor() - hold.captured.minor();
            if *part > left {
                return Err(AppError::internal(format!(
                    "hold {} has {left} left, {part} asked",
                    hold.id
                )));
            }
            let covered = debited.entry(hold.locked_account_id).or_insert(0);
            if *covered < *part {
                return Err(AppError::internal(format!(
                    "the entry does not debit the locked account of hold {}",
                    hold.id
                )));
            }
            *covered -= *part;
        }
        let posted = self.post(tx, entry).await?;
        if posted.replayed {
            return Ok(posted);
        }
        let now = self.clock.now();
        for (hold, part) in holds {
            let total = hold.captured.minor() + part;
            let close = (total == hold.amount.minor()).then_some(posted.id);
            infra::set_hold_captured(tx, hold.id, Amount::from_minor(total), close, now).await?;
        }
        Ok(posted)
    }

    /// Places a hold (LED-10): an entry from the member's `available` account of the wallet to its
    /// `locked` account, refused with `INSUFFICIENT_FUNDS` when available is short.
    ///
    /// # Errors
    /// As [`Ledger::post`].
    pub async fn place_hold(&self, tx: &mut Tx<'_>, hold: &NewHold) -> Result<Hold, AppError> {
        let key = |sub_balance| AccountKey {
            owner: Owner::Member(hold.member_id),
            asset_id: hold.asset_id,
            book: hold.book,
            wallet_type: hold.wallet_type,
            sub_balance,
        };
        let available = self.account(tx, &key(SubBalance::Available)).await?;
        let locked = self.account(tx, &key(SubBalance::Locked)).await?;
        let posted = self
            .post(
                tx,
                &NewEntry {
                    idempotency_key: hold.idempotency_key.clone(),
                    kind: hold.kind,
                    reference: hold.reference.clone(),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: available,
                            side: Side::Debit,
                            amount: hold.amount,
                        },
                        NewPosting {
                            account_id: locked,
                            side: Side::Credit,
                            amount: hold.amount,
                        },
                    ],
                },
            )
            .await?;
        if posted.replayed {
            // The same placement again (LED-20): the hold of the first entry.
            return infra::hold_by_place_entry(tx, posted.id)
                .await?
                .ok_or_else(|| AppError::internal("replayed hold entry without its hold"));
        }
        let placed = Hold {
            id: ids::new(),
            available_account_id: available,
            locked_account_id: locked,
            amount: hold.amount,
            captured: Amount::ZERO,
            status: HoldStatus::Open,
            place_entry_id: posted.id,
            close_entry_id: None,
        };
        infra::insert_hold(tx, &placed, hold.reference.as_deref(), self.clock.now()).await?;
        Ok(placed)
    }

    /// Releases a hold back to available (LED-11): what it has left after its captured parts
    /// (LED-13). An unknown hold → `None`; a closed one is returned as it is, with no new entry.
    ///
    /// # Errors
    /// As [`Ledger::post`].
    pub async fn release_hold(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        idempotency_key: &str,
    ) -> Result<Option<Hold>, AppError> {
        self.close(tx, hold_id, None, EntryKind::Transfer, idempotency_key)
            .await
    }

    /// Captures a hold (LED-11): what the locked amount has left after its captured parts (LED-13)
    /// moves to `to_account` (same asset) in an entry of `kind`. An unknown hold → `None`; a closed one is returned as it is.
    ///
    /// # Errors
    /// As [`Ledger::post`].
    pub async fn capture_hold(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        to_account: Uuid,
        kind: EntryKind,
        idempotency_key: &str,
    ) -> Result<Option<Hold>, AppError> {
        self.close(tx, hold_id, Some(to_account), kind, idempotency_key)
            .await
    }

    async fn close(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        capture_to: Option<Uuid>,
        kind: EntryKind,
        idempotency_key: &str,
    ) -> Result<Option<Hold>, AppError> {
        let Some(mut hold) = infra::lock_hold(tx, hold_id).await? else {
            return Ok(None);
        };
        if hold.status != HoldStatus::Open {
            return Ok(Some(hold));
        }
        let left = hold
            .amount
            .checked_sub(hold.captured)
            .map_err(|_| LedgerError::Overflow)?;
        let (to, status) = match capture_to {
            Some(to) => (to, HoldStatus::Captured),
            None => (hold.available_account_id, HoldStatus::Released),
        };
        let posted = self
            .post(
                tx,
                &NewEntry {
                    idempotency_key: idempotency_key.to_owned(),
                    kind,
                    reference: Some(format!("hold:{hold_id}")),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: hold.locked_account_id,
                            side: Side::Debit,
                            amount: left,
                        },
                        NewPosting {
                            account_id: to,
                            side: Side::Credit,
                            amount: left,
                        },
                    ],
                },
            )
            .await?;
        infra::close_hold(
            tx,
            hold_id,
            sql::hold_status(status),
            posted.id,
            self.clock.now(),
        )
        .await?;
        hold.status = status;
        hold.close_entry_id = Some(posted.id);
        Ok(Some(hold))
    }
}

/// The first entry of a repeated key, or the conflict (LED-20).
fn replayed(first: &KeyUse, fingerprint: &str) -> Result<PostedEntry, AppError> {
    domain::replay(&first.fingerprint, fingerprint)?;
    Ok(PostedEntry {
        id: first.entry_id,
        created_at_unix_ms: first.entry_created_at.timestamp_millis(),
        replayed: true,
    })
}

impl Ledger {
    /// The accounts of a member for an asset in a book with their cached balances (LED-5); with
    /// `lock` (inside a transaction) the balance rows stay locked until it ends.
    ///
    /// # Errors
    /// A database error.
    pub async fn member_balances(
        &self,
        conn: Conn<'_>,
        member_id: Uuid,
        asset_id: Uuid,
        book: Book,
        lock: bool,
    ) -> Result<Vec<MemberBalance>, AppError> {
        Ok(infra::member_balances(conn, member_id, asset_id, book, lock).await?)
    }
}
