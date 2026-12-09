//! Reads of one member's balances and ledger history (LED-5, LED-30): keyset pages (ENG-61).

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use oxb_mod_ledger_port::Uuid;

/// One (asset, book, wallet) of a member with its two sub-balances, in minor units.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct BalanceGroup {
    pub asset_id: Uuid,
    pub book: String,
    pub wallet_type: String,
    pub available: String,
    pub locked: String,
}

/// Where a balances page resumes: the last group of the previous page.
pub struct BalanceAfter {
    pub asset_id: Uuid,
    pub book: String,
    pub wallet_type: String,
}

/// What narrows a balances page.
pub struct BalanceFilter<'a> {
    pub book: &'a str,
    pub wallet_type: Option<&'a str>,
    pub asset_id: Option<Uuid>,
}

/// The member's balance groups after `after`, ordered by (asset, book, wallet), at most `limit`.
pub async fn balance_groups(
    conn: Conn<'_>,
    member: Uuid,
    filter: &BalanceFilter<'_>,
    after: Option<&BalanceAfter>,
    limit: i64,
) -> Result<Vec<BalanceGroup>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT a.asset_id, a.book::text AS book, a.wallet_type::text AS wallet_type, \
         COALESCE(SUM(b.balance) FILTER (WHERE a.sub_balance = 'available'), 0)::text AS available, \
         COALESCE(SUM(b.balance) FILTER (WHERE a.sub_balance = 'locked'), 0)::text AS locked \
         FROM ledger_accounts a JOIN ledger_balances b ON b.account_id = a.id \
         WHERE a.owner_user_id = $1 AND a.book::text = $2 \
         AND ($3::text IS NULL OR a.wallet_type::text = $3) \
         AND ($4::uuid IS NULL OR a.asset_id = $4) \
         GROUP BY a.asset_id, a.book, a.wallet_type \
         HAVING ($5::uuid IS NULL OR (a.asset_id, a.book::text, a.wallet_type::text) > ($5, $6, $7)) \
         ORDER BY a.asset_id, a.book::text, a.wallet_type::text LIMIT $8",
    )
    .bind(member)
    .bind(filter.book)
    .bind(filter.wallet_type)
    .bind(filter.asset_id)
    .bind(after.map(|a| a.asset_id))
    .bind(after.map(|a| a.book.as_str()))
    .bind(after.map(|a| a.wallet_type.as_str()))
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One posting of the member's history with its entry.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct HistoryRow {
    pub id: Uuid,
    pub entry_id: Uuid,
    pub kind: String,
    pub reference: Option<String>,
    pub asset_id: Uuid,
    pub wallet_type: String,
    pub sub_balance: String,
    pub side: String,
    pub amount: String,
    pub created_at: DateTime<Utc>,
}

/// What narrows a history page.
pub struct HistoryFilter<'a> {
    pub book: &'a str,
    pub asset_id: Option<Uuid>,
    pub wallet_type: Option<&'a str>,
    pub kind: Option<&'a str>,
}

/// The member's postings, newest first, strictly before `after` (`created_at`, `id`), at most `limit`.
pub async fn history(
    conn: Conn<'_>,
    member: Uuid,
    filter: &HistoryFilter<'_>,
    after: Option<(DateTime<Utc>, Uuid)>,
    limit: i64,
) -> Result<Vec<HistoryRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT p.id, p.entry_id, e.kind::text AS kind, e.reference, p.asset_id, \
         a.wallet_type::text AS wallet_type, a.sub_balance::text AS sub_balance, \
         p.side::text AS side, p.amount::text AS amount, p.created_at \
         FROM ledger_postings p \
         JOIN ledger_accounts a ON a.id = p.account_id \
         JOIN ledger_entries e ON e.id = p.entry_id AND e.created_at = p.created_at \
         WHERE a.owner_user_id = $1 AND a.book::text = $2 \
         AND ($3::uuid IS NULL OR p.asset_id = $3) \
         AND ($4::text IS NULL OR a.wallet_type::text = $4) \
         AND ($5::text IS NULL OR e.kind::text = $5) \
         AND ($6::timestamptz IS NULL OR (p.created_at, p.id) < ($6, $7)) \
         ORDER BY p.created_at DESC, p.id DESC LIMIT $8",
    )
    .bind(member)
    .bind(filter.book)
    .bind(filter.asset_id)
    .bind(filter.wallet_type)
    .bind(filter.kind)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
