//! Reads of one account that never open it.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Db, DbError};
use oxb_mod_ledger_port::{AccountFlow, AccountKey, FlowFilter, Owner, Uuid};

use crate::domain::sql;

fn minor(text: &str) -> Result<i128, DbError> {
    text.parse::<i128>()
        .map_err(|_| DbError::Other(sqlx::Error::Decode(format!("bad amount {text}").into())))
}

/// The account of `key`, absent before its first entry.
pub async fn account_id(db: &Db, key: &AccountKey) -> Result<Option<Uuid>, DbError> {
    let (owner_column, member, system) = match &key.owner {
        Owner::Member(id) => ("owner_user_id = $1::uuid", Some(*id), None),
        Owner::System(name) => ("system_name = $2", None, Some(name.as_str())),
    };
    let mut conn = db.conn().acquire().await?;
    let row: Option<(Uuid,)> = sqlx::query_as(&format!(
        "SELECT id FROM ledger_accounts WHERE {owner_column} AND asset_id = $3 \
         AND book = $4::text AND wallet_type = $5::text AND sub_balance = $6::text"
    ))
    .bind(member)
    .bind(system)
    .bind(key.asset_id)
    .bind(sql::book(key.book))
    .bind(sql::wallet_type(key.wallet_type))
    .bind(sql::sub_balance(key.sub_balance))
    .fetch_optional(&mut *conn)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(row.map(|r| r.0))
}

/// The cached balance of `account` in minor units.
pub async fn balance(db: &Db, account: Uuid) -> Result<i128, DbError> {
    let mut conn = db.conn().acquire().await?;
    let row: Option<(String,)> =
        sqlx::query_as("SELECT balance::text FROM ledger_balances WHERE account_id = $1")
            .bind(account)
            .fetch_optional(&mut *conn)
            .await
            .map_err(DbError::from_sqlx)?;
    row.map_or(Ok(0), |r| minor(&r.0))
}

/// Whether a `trade` entry other than a hold placement (LED-10) posts to a real account of the
/// member in the asset at or after `since` (WAL-26).
pub async fn traded_since(
    db: &Db,
    member: Uuid,
    asset_id: Uuid,
    since: DateTime<Utc>,
) -> Result<bool, DbError> {
    let mut conn = db.conn().acquire().await?;
    let (traded,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM ledger_accounts a          JOIN ledger_postings p ON p.account_id = a.id AND p.created_at >= $3          JOIN ledger_entries e ON e.id = p.entry_id AND e.created_at = p.created_at          WHERE a.owner_user_id = $1 AND a.asset_id = $2 AND a.book = 'real'          AND e.kind = 'trade'          AND NOT EXISTS (SELECT 1 FROM ledger_holds h WHERE h.place_entry_id = e.id))",
    )
    .bind(member)
    .bind(asset_id)
    .bind(since)
    .fetch_one(&mut *conn)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(traded)
}

#[derive(sqlx::FromRow)]
struct FlowRow {
    id: Uuid,
    created_at: DateTime<Utc>,
    kind: String,
    reference: Option<String>,
    delta: String,
    volume: String,
}

/// The entries `filter` selects, newest first; `account` is `None` for an account not opened yet.
pub async fn flows(
    db: &Db,
    account: Option<Uuid>,
    filter: FlowFilter,
    after: Option<(DateTime<Utc>, Uuid)>,
    limit: i64,
) -> Result<Vec<AccountFlow>, DbError> {
    let (at, id) = after.unzip();
    let mut conn = db.conn().acquire().await?;
    let rows: Vec<FlowRow> = sqlx::query_as(
        "SELECT e.id, e.created_at, e.kind::text AS kind, e.reference, \
         COALESCE(SUM(CASE WHEN p.account_id = $1 THEN \
             CASE WHEN p.side = a.normal_side THEN p.amount ELSE -p.amount END \
             ELSE 0 END), 0)::text AS delta, \
         COALESCE(SUM(CASE WHEN p.side = 'debit' THEN p.amount ELSE 0 END), 0)::text AS volume \
         FROM ledger_entries e \
         JOIN ledger_postings p ON p.entry_id = e.id AND p.created_at = e.created_at \
         JOIN ledger_accounts a ON a.id = p.account_id \
         WHERE (($2::bool AND e.kind = 'liquidation') OR (NOT $2::bool AND EXISTS ( \
             SELECT 1 FROM ledger_postings fp WHERE fp.entry_id = e.id \
             AND fp.created_at = e.created_at AND fp.account_id = $1))) \
         AND ($3::timestamptz IS NULL OR (e.created_at, e.id) < ($3::timestamptz, $4::uuid)) \
         GROUP BY e.id, e.created_at, e.kind, e.reference \
         ORDER BY e.created_at DESC, e.id DESC LIMIT $5",
    )
    .bind(account)
    .bind(filter == FlowFilter::Liquidations)
    .bind(at)
    .bind(id)
    .bind(limit)
    .fetch_all(&mut *conn)
    .await
    .map_err(DbError::from_sqlx)?;
    rows.into_iter()
        .map(|r| {
            Ok(AccountFlow {
                entry_id: r.id,
                created_at: r.created_at,
                kind: r.kind,
                reference: r.reference,
                delta: minor(&r.delta)?,
                volume: minor(&r.volume)?,
            })
        })
        .collect()
}
