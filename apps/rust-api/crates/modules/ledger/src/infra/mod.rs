//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582). Amounts cross the
//! wire as text (`numeric(39,0)` ↔ `i128`), enums as their labels (text columns).

pub mod adjustments;
pub mod history;
pub mod metrics;
mod partitions;
pub mod reconcile;

pub use partitions::{PartitionReport, ensure_partitions};

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use oxb_mod_ledger_port::{
    AccountKey, Amount, Balance, Book, Hold, MemberBalance, Owner, Uuid, WalletType,
};

use crate::domain::{AccountInfo, sql};

fn amount(text: &str) -> Result<Amount, DbError> {
    text.parse::<Amount>()
        .map_err(|_| DbError::Other(sqlx::Error::Decode(format!("bad amount {text}").into())))
}

/// Finds the account of `key`, opening it (and its zero `ledger_balances` row) the first time.
pub async fn find_or_open_account(
    tx: &mut Tx<'_>,
    key: &AccountKey,
    new_id: Uuid,
    normal_side: &str,
    now: DateTime<Utc>,
) -> Result<Uuid, DbError> {
    let (member, system) = match &key.owner {
        Owner::Member(id) => (Some(*id), None),
        Owner::System(name) => (None, Some(name.as_str())),
    };
    let conflict = if member.is_some() {
        "(owner_user_id, asset_id, book, wallet_type, sub_balance) WHERE owner_user_id IS NOT NULL"
    } else {
        "(system_name, asset_id, book, wallet_type, sub_balance) WHERE system_name IS NOT NULL"
    };
    let inserted: Option<(Uuid,)> = sqlx::query_as(&format!(
        "INSERT INTO ledger_accounts \
         (id, owner_user_id, system_name, asset_id, book, wallet_type, sub_balance, normal_side, created_at) \
         VALUES ($1, $2, $3, $4, $5::text, $6::text, $7::text, \
         $8::text, $9) ON CONFLICT {conflict} DO NOTHING RETURNING id"
    ))
    .bind(new_id)
    .bind(member)
    .bind(system)
    .bind(key.asset_id)
    .bind(sql::book(key.book))
    .bind(sql::wallet_type(key.wallet_type))
    .bind(sql::sub_balance(key.sub_balance))
    .bind(normal_side)
    .bind(now)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    if let Some((id,)) = inserted {
        sqlx::query(
            "INSERT INTO ledger_balances (account_id, balance, version, updated_at) VALUES ($1, 0, 0, $2)",
        )
        .bind(id)
        .bind(now)
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
        return Ok(id);
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "SELECT id FROM ledger_accounts WHERE owner_user_id IS NOT DISTINCT FROM $1 \
         AND system_name IS NOT DISTINCT FROM $2 AND asset_id = $3 AND book = $4::text \
         AND wallet_type = $5::text AND sub_balance = $6::text",
    )
    .bind(member)
    .bind(system)
    .bind(key.asset_id)
    .bind(sql::book(key.book))
    .bind(sql::wallet_type(key.wallet_type))
    .bind(sql::sub_balance(key.sub_balance))
    .fetch_one(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(id)
}

/// The account id and cached balance of each of `keys`, in order; `None` for an account not
/// opened yet. One statement whatever the number of keys (a member key reads the member index, a
/// system key the system one).
pub async fn find_accounts(
    conn: Conn<'_>,
    keys: &[AccountKey],
) -> Result<Vec<Option<(Uuid, Amount)>>, DbError> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let mut members = Vec::with_capacity(keys.len());
    let mut systems = Vec::with_capacity(keys.len());
    let mut assets = Vec::with_capacity(keys.len());
    let mut books = Vec::with_capacity(keys.len());
    let mut wallets = Vec::with_capacity(keys.len());
    let mut subs = Vec::with_capacity(keys.len());
    for key in keys {
        match &key.owner {
            Owner::Member(id) => {
                members.push(Some(*id));
                systems.push(None);
            }
            Owner::System(name) => {
                members.push(None);
                systems.push(Some(name.clone()));
            }
        }
        assets.push(key.asset_id);
        books.push(sql::book(key.book));
        wallets.push(sql::wallet_type(key.wallet_type));
        subs.push(sql::sub_balance(key.sub_balance));
    }
    let mut guard = conn.acquire().await?;
    let rows: Vec<(i64, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT k.i, f.id, f.balance FROM unnest($1::uuid[], $2::text[], $3::uuid[], $4::text[], \
         $5::text[], $6::text[]) WITH ORDINALITY AS k(member, system, asset, book, wallet_type, \
         sub_balance, i) \
         LEFT JOIN LATERAL (SELECT a.id, b.balance::text AS balance FROM ledger_accounts a \
         JOIN ledger_balances b ON b.account_id = a.id \
         WHERE a.owner_user_id = k.member AND a.asset_id = k.asset \
         AND a.book = k.book::ledger_book AND a.wallet_type = k.wallet_type::ledger_wallet_type \
         AND a.sub_balance = k.sub_balance::ledger_sub_balance \
         UNION ALL SELECT a.id, b.balance::text FROM ledger_accounts a \
         JOIN ledger_balances b ON b.account_id = a.id \
         WHERE a.system_name = k.system AND a.asset_id = k.asset \
         AND a.book = k.book::ledger_book AND a.wallet_type = k.wallet_type::ledger_wallet_type \
         AND a.sub_balance = k.sub_balance::ledger_sub_balance LIMIT 1) f ON true ORDER BY k.i",
    )
    .bind(&members)
    .bind(&systems)
    .bind(&assets)
    .bind(&books)
    .bind(&wallets)
    .bind(&subs)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    rows.into_iter()
        .map(|(_, id, balance)| match (id, balance) {
            (Some(id), Some(b)) => Ok(Some((id, amount(&b)?))),
            _ => Ok(None),
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct AccountRow {
    id: Uuid,
    asset_id: Uuid,
    book: String,
    is_member: bool,
    normal_side: String,
}

/// The accounts of `ids` that exist.
pub async fn accounts(tx: &mut Tx<'_>, ids: &[Uuid]) -> Result<Vec<AccountInfo>, DbError> {
    let rows: Vec<AccountRow> = sqlx::query_as(
        "SELECT id, asset_id, book::text AS book, owner_user_id IS NOT NULL AS is_member, normal_side::text AS normal_side \
         FROM ledger_accounts WHERE id = ANY($1::uuid[])",
    )
    .bind(ids)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(rows
        .into_iter()
        .map(|r| AccountInfo {
            id: r.id,
            asset_id: r.asset_id,
            book: sql::parse_book(&r.book),
            is_member: r.is_member,
            normal_side: sql::parse_side(&r.normal_side),
        })
        .collect())
}

#[derive(sqlx::FromRow)]
struct BalanceRow {
    account_id: Uuid,
    balance: String,
    version: i64,
}

impl TryFrom<BalanceRow> for Balance {
    type Error = DbError;
    fn try_from(r: BalanceRow) -> Result<Self, DbError> {
        Ok(Balance {
            account_id: r.account_id,
            balance: amount(&r.balance)?,
            version: r.version,
        })
    }
}

/// Locks the balance rows of `ids` in account-id order (LED-21) and returns them.
pub async fn lock_balances(tx: &mut Tx<'_>, ids: &[Uuid]) -> Result<Vec<Balance>, DbError> {
    let rows: Vec<BalanceRow> = sqlx::query_as(
        "SELECT account_id, balance::text AS balance, version FROM ledger_balances \
         WHERE account_id = ANY($1::uuid[]) ORDER BY account_id FOR UPDATE",
    )
    .bind(ids)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    rows.into_iter().map(Balance::try_from).collect()
}

/// The cached balances of `ids` (LED-5), without a lock.
pub async fn balances(conn: Conn<'_>, ids: &[Uuid]) -> Result<Vec<Balance>, DbError> {
    let mut guard = conn.acquire().await?;
    let rows: Vec<BalanceRow> = sqlx::query_as(
        "SELECT account_id, balance::text AS balance, version FROM ledger_balances \
         WHERE account_id = ANY($1::uuid[]) ORDER BY account_id",
    )
    .bind(ids)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    rows.into_iter().map(Balance::try_from).collect()
}

/// Σ cached balances of the real book's credit-normal accounts of `asset_id` (member wallets, locked
/// holds and system liabilities such as `fees`): what the exchange owes in the asset (WAL-27), in
/// minor units. Without a lock; a transient mismatch with the chain is the reconciler's tolerance.
pub async fn real_liabilities(conn: Conn<'_>, asset_id: Uuid) -> Result<String, DbError> {
    let mut guard = conn.acquire().await?;
    let (sum,): (String,) = sqlx::query_as(
        "SELECT COALESCE(SUM(b.balance), 0)::text FROM ledger_accounts a \
         JOIN ledger_balances b ON b.account_id = a.id \
         WHERE a.asset_id = $1 AND a.book = 'real' AND a.normal_side = 'credit'",
    )
    .bind(asset_id)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(sum)
}

/// One row to write: the entry.
pub struct EntryRow<'a> {
    pub id: Uuid,
    pub idempotency_key: &'a str,
    pub kind: &'static str,
    pub reference: Option<&'a str>,
    pub reverses_entry_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

/// The postings of one entry, column by column.
#[derive(Default)]
pub struct PostingRows {
    pub ids: Vec<Uuid>,
    pub accounts: Vec<Uuid>,
    pub assets: Vec<Uuid>,
    pub sides: Vec<String>,
    pub amounts: Vec<String>,
}

/// Writes the entry and its postings (the deferred trigger checks LED-3 again at commit).
pub async fn insert_entry(
    tx: &mut Tx<'_>,
    e: &EntryRow<'_>,
    p: &PostingRows,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO ledger_entries (id, idempotency_key, kind, reference, reverses_entry_id, created_at) \
         VALUES ($1, $2, $3::text, $4, $5, $6)",
    )
    .bind(e.id)
    .bind(e.idempotency_key)
    .bind(e.kind)
    .bind(e.reference)
    .bind(e.reverses_entry_id)
    .bind(e.created_at)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query(
        "INSERT INTO ledger_postings (id, entry_id, account_id, asset_id, side, amount, created_at) \
         SELECT u.id, $2, u.account_id, u.asset_id, u.side::text, u.amount::numeric, $3 \
         FROM UNNEST($1::uuid[], $4::uuid[], $5::uuid[], $6::text[], $7::text[]) \
         AS u(id, account_id, asset_id, side, amount)",
    )
    .bind(&p.ids)
    .bind(e.id)
    .bind(e.created_at)
    .bind(&p.accounts)
    .bind(&p.assets)
    .bind(&p.sides)
    .bind(&p.amounts)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// Writes a new cached balance if the row is still at `version` (LED-5); false when it moved.
pub async fn set_balance(
    tx: &mut Tx<'_>,
    account_id: Uuid,
    balance: i128,
    version: i64,
    now: DateTime<Utc>,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE ledger_balances SET balance = $2::numeric, version = version + 1, updated_at = $4 \
         WHERE account_id = $1 AND version = $3",
    )
    .bind(account_id)
    .bind(balance.to_string())
    .bind(version)
    .bind(now)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(done.rows_affected() == 1)
}

#[derive(sqlx::FromRow)]
struct HoldRow {
    id: Uuid,
    available_account_id: Uuid,
    locked_account_id: Uuid,
    amount: String,
    captured: String,
    status: String,
    place_entry_id: Uuid,
    close_entry_id: Option<Uuid>,
}

impl TryFrom<HoldRow> for Hold {
    type Error = DbError;
    fn try_from(r: HoldRow) -> Result<Self, DbError> {
        Ok(Hold {
            id: r.id,
            available_account_id: r.available_account_id,
            locked_account_id: r.locked_account_id,
            amount: amount(&r.amount)?,
            captured: amount(&r.captured)?,
            status: sql::parse_hold_status(&r.status),
            place_entry_id: r.place_entry_id,
            close_entry_id: r.close_entry_id,
        })
    }
}

/// Stores a newly placed hold (LED-10).
pub async fn insert_hold(
    tx: &mut Tx<'_>,
    hold: &Hold,
    reference: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO ledger_holds (id, available_account_id, locked_account_id, amount, status, \
         place_entry_id, reference, created_at) VALUES ($1, $2, $3, $4::numeric, 'open', $5, $6, $7)",
    )
    .bind(hold.id)
    .bind(hold.available_account_id)
    .bind(hold.locked_account_id)
    .bind(hold.amount.to_string())
    .bind(hold.place_entry_id)
    .bind(reference)
    .bind(now)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// Locks one hold (LED-11: closed exactly once).
pub async fn lock_hold(tx: &mut Tx<'_>, id: Uuid) -> Result<Option<Hold>, DbError> {
    let row: Option<HoldRow> = sqlx::query_as(
        "SELECT id, available_account_id, locked_account_id, amount::text AS amount, \
         captured::text AS captured, status::text AS status, place_entry_id, close_entry_id \
         FROM ledger_holds WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    row.map(Hold::try_from).transpose()
}

/// Closes an open hold with the entry that released or captured it.
pub async fn close_hold(
    tx: &mut Tx<'_>,
    id: Uuid,
    status: &'static str,
    entry_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE ledger_holds SET status = $2::text, close_entry_id = $3, closed_at = $4 \
         WHERE id = $1 AND status = 'open'",
    )
    .bind(id)
    .bind(status)
    .bind(entry_id)
    .bind(now)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// An open hold found by its reference, with the asset, book and wallet of its accounts.
pub struct OpenHold {
    pub hold: Hold,
    pub asset_id: Uuid,
    pub book: Book,
    pub wallet_type: WalletType,
}

#[derive(sqlx::FromRow)]
struct OpenHoldRow {
    #[sqlx(flatten)]
    hold: HoldRow,
    asset_id: Uuid,
    book: String,
    wallet_type: String,
}

/// Locks the open hold whose reference is `reference` (LED-13, LED-22); `None` when no hold with
/// that reference is open. Two open holds with one reference are refused: a caller bug.
pub async fn lock_open_hold_by_reference(
    tx: &mut Tx<'_>,
    reference: &str,
) -> Result<Option<OpenHold>, DbError> {
    let rows: Vec<OpenHoldRow> = sqlx::query_as(
        "SELECT h.id, h.available_account_id, h.locked_account_id, h.amount::text AS amount, \
         h.captured::text AS captured, h.status::text AS status, h.place_entry_id, h.close_entry_id, \
         a.asset_id, a.book::text AS book, a.wallet_type::text AS wallet_type \
         FROM ledger_holds h JOIN ledger_accounts a ON a.id = h.locked_account_id \
         WHERE h.reference = $1 AND h.status = 'open' ORDER BY h.id LIMIT 2 FOR UPDATE OF h",
    )
    .bind(reference)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    if rows.len() > 1 {
        return Err(DbError::Other(sqlx::Error::Protocol(format!(
            "two open holds with reference {reference}"
        ))));
    }
    let Some(r) = rows.into_iter().next() else {
        return Ok(None);
    };
    Ok(Some(OpenHold {
        hold: Hold::try_from(r.hold)?,
        asset_id: r.asset_id,
        book: sql::parse_book(&r.book),
        wallet_type: sql::parse_wallet_type(&r.wallet_type),
    }))
}

#[derive(sqlx::FromRow)]
struct ReferencedHoldRow {
    reference: String,
    #[sqlx(flatten)]
    open: OpenHoldRow,
}

/// Locks the open holds of `references` in hold-id order (LED-21: holds before balances, each in
/// id order) and returns each with its reference. The caller maps references to holds; two open
/// holds of one reference are left to [`lock_open_hold_by_reference`] to refuse.
pub async fn lock_open_holds_by_references(
    tx: &mut Tx<'_>,
    references: &[String],
) -> Result<Vec<(String, OpenHold)>, DbError> {
    if references.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<ReferencedHoldRow> = sqlx::query_as(
        "SELECT h.reference, h.id, h.available_account_id, h.locked_account_id, \
         h.amount::text AS amount, h.captured::text AS captured, h.status::text AS status, \
         h.place_entry_id, h.close_entry_id, \
         a.asset_id, a.book::text AS book, a.wallet_type::text AS wallet_type \
         FROM ledger_holds h JOIN ledger_accounts a ON a.id = h.locked_account_id \
         WHERE h.reference = ANY($1::text[]) AND h.status = 'open' ORDER BY h.id FOR UPDATE OF h",
    )
    .bind(references)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    rows.into_iter()
        .map(|r| {
            Ok((
                r.reference,
                OpenHold {
                    hold: Hold::try_from(r.open.hold)?,
                    asset_id: r.open.asset_id,
                    book: sql::parse_book(&r.open.book),
                    wallet_type: sql::parse_wallet_type(&r.open.wallet_type),
                },
            ))
        })
        .collect()
}

/// Records a part captured from an open hold (LED-13): `captured` becomes `captured`; when
/// `close_entry` is given the hold closes `captured` with that entry.
pub async fn set_hold_captured(
    tx: &mut Tx<'_>,
    id: Uuid,
    captured: Amount,
    close_entry: Option<Uuid>,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE ledger_holds SET captured = $2::numeric, \
         status = CASE WHEN $3::uuid IS NULL THEN status ELSE 'captured'::text END, \
         close_entry_id = $3, closed_at = CASE WHEN $3::uuid IS NULL THEN NULL ELSE $4 END \
         WHERE id = $1 AND status = 'open'",
    )
    .bind(id)
    .bind(captured.to_string())
    .bind(close_entry)
    .bind(now)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// The entries of [`insert_entries`], column by column.
#[derive(Default)]
pub struct EntryRows {
    pub ids: Vec<Uuid>,
    pub keys: Vec<String>,
    pub kinds: Vec<&'static str>,
    pub references: Vec<Option<String>>,
    pub reverses: Vec<Option<Uuid>>,
}

/// Writes several entries and their postings in two statements (`p.entry_ids` gives each
/// posting's entry), all at `created_at` (the deferred trigger checks LED-3 again at commit).
pub async fn insert_entries(
    tx: &mut Tx<'_>,
    e: &EntryRows,
    p: &PostingRows,
    entry_ids: &[Uuid],
    created_at: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO ledger_entries (id, idempotency_key, kind, reference, reverses_entry_id, created_at) \
         SELECT u.id, u.key, u.kind::ledger_entry_kind, u.reference, u.reverses, $6 \
         FROM UNNEST($1::uuid[], $2::text[], $3::text[], $4::text[], $5::uuid[]) \
         AS u(id, key, kind, reference, reverses)",
    )
    .bind(&e.ids)
    .bind(&e.keys)
    .bind(&e.kinds)
    .bind(&e.references)
    .bind(&e.reverses)
    .bind(created_at)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query(
        "INSERT INTO ledger_postings (id, entry_id, account_id, asset_id, side, amount, created_at) \
         SELECT u.id, u.entry_id, u.account_id, u.asset_id, u.side::ledger_side, u.amount::numeric, $7 \
         FROM UNNEST($1::uuid[], $2::uuid[], $3::uuid[], $4::uuid[], $5::text[], $6::text[]) \
         AS u(id, entry_id, account_id, asset_id, side, amount)",
    )
    .bind(&p.ids)
    .bind(entry_ids)
    .bind(&p.accounts)
    .bind(&p.assets)
    .bind(&p.sides)
    .bind(&p.amounts)
    .bind(created_at)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// Sets several cached balances, each under its version (LED-5) in one statement; returns how
/// many rows moved (one per account when no version moved under its lock).
pub async fn set_balances(
    tx: &mut Tx<'_>,
    rows: &[(Uuid, i128, i64)],
    now: DateTime<Utc>,
) -> Result<u64, DbError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.0).collect();
    let balances: Vec<String> = rows.iter().map(|r| r.1.to_string()).collect();
    let versions: Vec<i64> = rows.iter().map(|r| r.2).collect();
    let done = sqlx::query(
        "UPDATE ledger_balances b SET balance = u.balance::numeric, version = b.version + 1, \
         updated_at = $4 FROM UNNEST($1::uuid[], $2::text[], $3::bigint[]) AS u(id, balance, version) \
         WHERE b.account_id = u.id AND b.version = u.version",
    )
    .bind(&ids)
    .bind(&balances)
    .bind(&versions)
    .bind(now)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(done.rows_affected())
}

/// The first uses of `keys` in `book` that exist, by key.
pub async fn find_keys(
    tx: &mut Tx<'_>,
    book: Book,
    keys: &[String],
) -> Result<Vec<(String, KeyUse)>, DbError> {
    let rows: Vec<(String, String, Uuid, DateTime<Utc>)> = sqlx::query_as(
        "SELECT idempotency_key, fingerprint, entry_id, entry_created_at FROM ledger_idempotency_keys \
         WHERE book = $1::ledger_book AND idempotency_key = ANY($2::text[])",
    )
    .bind(sql::book(book))
    .bind(keys)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(rows
        .into_iter()
        .map(|(key, fingerprint, entry_id, entry_created_at)| {
            (
                key,
                KeyUse {
                    fingerprint,
                    entry_id,
                    entry_created_at,
                },
            )
        })
        .collect())
}

/// Claims several keys of `book` in one statement; returns how many were claimed (fewer when
/// another transaction claimed one first).
pub async fn claim_keys(
    tx: &mut Tx<'_>,
    book: Book,
    keys: &[String],
    fingerprints: &[String],
    entry_ids: &[Uuid],
    entry_created_at: DateTime<Utc>,
) -> Result<usize, DbError> {
    let won: Vec<(Uuid,)> = sqlx::query_as(
        "INSERT INTO ledger_idempotency_keys (book, idempotency_key, fingerprint, entry_id, entry_created_at) \
         SELECT $1::ledger_book, u.key, u.fingerprint, u.entry_id, $5 \
         FROM UNNEST($2::text[], $3::text[], $4::uuid[]) AS u(key, fingerprint, entry_id) \
         ON CONFLICT (book, idempotency_key) DO NOTHING RETURNING entry_id",
    )
    .bind(sql::book(book))
    .bind(keys)
    .bind(fingerprints)
    .bind(entry_ids)
    .bind(entry_created_at)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(won.len())
}

/// The first use of an idempotency key (LED-20).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct KeyUse {
    pub fingerprint: String,
    pub entry_id: Uuid,
    pub entry_created_at: DateTime<Utc>,
}

/// The first use of `key` in `book`, if any.
pub async fn find_key(tx: &mut Tx<'_>, book: Book, key: &str) -> Result<Option<KeyUse>, DbError> {
    sqlx::query_as(
        "SELECT fingerprint, entry_id, entry_created_at FROM ledger_idempotency_keys \
         WHERE book = $1::text AND idempotency_key = $2",
    )
    .bind(sql::book(book))
    .bind(key)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// Claims `key` in `book` for a new entry. When another transaction claimed it first, waits for
/// it (the primary key) and returns that first use; `None` when this claim won.
pub async fn claim_key(
    tx: &mut Tx<'_>,
    book: Book,
    key: &str,
    first: &KeyUse,
) -> Result<Option<KeyUse>, DbError> {
    let won: Option<(Uuid,)> = sqlx::query_as(
        "INSERT INTO ledger_idempotency_keys (book, idempotency_key, fingerprint, entry_id, entry_created_at) \
         VALUES ($1::text, $2, $3, $4, $5) ON CONFLICT (book, idempotency_key) DO NOTHING RETURNING entry_id",
    )
    .bind(sql::book(book))
    .bind(key)
    .bind(&first.fingerprint)
    .bind(first.entry_id)
    .bind(first.entry_created_at)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    if won.is_some() {
        return Ok(None);
    }
    find_key(tx, book, key).await
}

/// The hold placed by `entry_id` (a replayed placement, LED-20).
pub async fn hold_by_place_entry(tx: &mut Tx<'_>, entry_id: Uuid) -> Result<Option<Hold>, DbError> {
    let row: Option<HoldRow> = sqlx::query_as(
        "SELECT id, available_account_id, locked_account_id, amount::text AS amount, \
         captured::text AS captured, status::text AS status, place_entry_id, close_entry_id \
         FROM ledger_holds WHERE place_entry_id = $1",
    )
    .bind(entry_id)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    row.map(Hold::try_from).transpose()
}

/// The last event sequence the ledger-writer applied from `subject` (0 = none).
pub async fn writer_cursor(tx: &mut Tx<'_>, subject: &str) -> Result<u64, DbError> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT last_seq FROM ledger_writer_cursors WHERE subject = $1")
            .bind(subject)
            .fetch_optional(tx.executor())
            .await
            .map_err(DbError::from_sqlx)?;
    Ok(row.map_or(0, |(s,)| u64::try_from(s).unwrap_or(0)))
}

/// Moves the writer's cursor of `subject` to `last_seq`, in the batch's transaction.
pub async fn set_writer_cursor(
    tx: &mut Tx<'_>,
    subject: &str,
    last_seq: u64,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let seq = i64::try_from(last_seq)
        .map_err(|_| DbError::Other(sqlx::Error::Decode("sequence overflow".into())))?;
    sqlx::query(
        "INSERT INTO ledger_writer_cursors (subject, last_seq, updated_at) VALUES ($1, $2, $3) \
         ON CONFLICT (subject) DO UPDATE SET last_seq = GREATEST(ledger_writer_cursors.last_seq, EXCLUDED.last_seq), \
         updated_at = EXCLUDED.updated_at",
    )
    .bind(subject)
    .bind(seq)
    .bind(now)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct MemberBalanceRow {
    account_id: Uuid,
    wallet_type: String,
    sub_balance: String,
    balance: String,
}

/// The accounts a member has for `asset_id` in `book`, with their cached balances; locks the
/// balance rows when `lock` (the caller is in a transaction).
pub async fn member_balances(
    conn: Conn<'_>,
    member_id: Uuid,
    asset_id: Uuid,
    book: Book,
    lock: bool,
) -> Result<Vec<MemberBalance>, DbError> {
    let mut guard = conn.acquire().await?;
    let rows: Vec<MemberBalanceRow> = sqlx::query_as(&format!(
        "SELECT a.id AS account_id, a.wallet_type::text AS wallet_type, \
         a.sub_balance::text AS sub_balance, b.balance::text AS balance \
         FROM ledger_accounts a JOIN ledger_balances b ON b.account_id = a.id \
         WHERE a.owner_user_id = $1 AND a.asset_id = $2 AND a.book = $3::text \
         ORDER BY a.id{}",
        if lock { " FOR UPDATE OF b" } else { "" }
    ))
    .bind(member_id)
    .bind(asset_id)
    .bind(sql::book(book))
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    rows.into_iter()
        .map(|r| {
            Ok(MemberBalance {
                account_id: r.account_id,
                wallet_type: sql::parse_wallet_type(&r.wallet_type),
                sub_balance: sql::parse_sub_balance(&r.sub_balance),
                balance: amount(&r.balance)?,
            })
        })
        .collect()
}
