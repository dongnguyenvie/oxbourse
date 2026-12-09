//! The `ledger_adjustments` rows (XAD-31): the four-eyes record of a staff adjustment. The entry an
//! approval posts goes through `Ledger::post` like any other.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use oxb_mod_ledger_port::{Amount, Uuid, WalletType};

use crate::domain::adjustment::{Adjustment, AdjustmentStatus};
use crate::domain::sql;

fn wallet_type(s: &str) -> WalletType {
    match s {
        "futures" => WalletType::Futures,
        "binary" => WalletType::Binary,
        "funding" => WalletType::Funding,
        _ => WalletType::Spot,
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    owner_user_id: Uuid,
    asset_id: Uuid,
    book: String,
    wallet_type: String,
    side: String,
    amount: String,
    reason: String,
    status: String,
    requested_by: Uuid,
    decided_by: Option<Uuid>,
    decision_note: Option<String>,
    entry_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    decided_at: Option<DateTime<Utc>>,
}

impl TryFrom<Row> for Adjustment {
    type Error = DbError;

    fn try_from(r: Row) -> Result<Self, DbError> {
        let amount: Amount = r.amount.parse().map_err(|_| {
            DbError::Other(sqlx::Error::Decode(
                format!("bad amount {}", r.amount).into(),
            ))
        })?;
        Ok(Adjustment {
            id: r.id,
            member_id: r.owner_user_id,
            asset_id: r.asset_id,
            book: sql::parse_book(&r.book),
            wallet_type: wallet_type(&r.wallet_type),
            side: sql::parse_side(&r.side),
            amount,
            reason: r.reason,
            status: AdjustmentStatus::parse(&r.status),
            requested_by: r.requested_by,
            decided_by: r.decided_by,
            decision_note: r.decision_note,
            entry_id: r.entry_id,
            created_at: r.created_at,
            decided_at: r.decided_at,
        })
    }
}

const COLUMNS: &str = "id, owner_user_id, asset_id, book::text AS book, \
     wallet_type::text AS wallet_type, side::text AS side, amount::text AS amount, reason, \
     status::text AS status, requested_by, decided_by, decision_note, entry_id, created_at, \
     decided_at";

/// Records a `pending` adjustment.
pub async fn insert(tx: &mut Tx<'_>, a: &Adjustment) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO ledger_adjustments \
         (id, owner_user_id, asset_id, book, wallet_type, side, amount, reason, status, \
          requested_by, created_at) \
         VALUES ($1, $2, $3, $4::ledger_book, $5::ledger_wallet_type, $6::ledger_side, \
          $7::numeric, $8, 'pending', $9, $10)",
    )
    .bind(a.id)
    .bind(a.member_id)
    .bind(a.asset_id)
    .bind(sql::book(a.book))
    .bind(sql::wallet_type(a.wallet_type))
    .bind(sql::side(a.side))
    .bind(a.amount.to_string())
    .bind(&a.reason)
    .bind(a.requested_by)
    .bind(a.created_at)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// One adjustment.
pub async fn get(conn: Conn<'_>, id: Uuid) -> Result<Option<Adjustment>, DbError> {
    let mut guard = conn.acquire().await?;
    let row: Option<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM ledger_adjustments WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    row.map(Adjustment::try_from).transpose()
}

/// One adjustment, its row locked until `tx` ends: two approvals never both post.
pub async fn lock(tx: &mut Tx<'_>, id: Uuid) -> Result<Option<Adjustment>, DbError> {
    let row: Option<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM ledger_adjustments WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    row.map(Adjustment::try_from).transpose()
}

/// Adjustments newest first, of `status` when given, strictly after the keyset `(created_at, id)`.
pub async fn list(
    conn: Conn<'_>,
    status: Option<AdjustmentStatus>,
    member_id: Option<Uuid>,
    after: Option<(DateTime<Utc>, Uuid)>,
    limit: i64,
) -> Result<Vec<Adjustment>, DbError> {
    let mut guard = conn.acquire().await?;
    let (at, id) = after.unzip();
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM ledger_adjustments \
         WHERE ($1::text IS NULL OR status::text = $1) \
         AND ($2::uuid IS NULL OR owner_user_id = $2) \
         AND ($3::timestamptz IS NULL OR (created_at, id) < ($3, $4)) \
         ORDER BY created_at DESC, id DESC LIMIT $5"
    ))
    .bind(status.map(AdjustmentStatus::label))
    .bind(member_id)
    .bind(at)
    .bind(id)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    rows.into_iter().map(Adjustment::try_from).collect()
}

/// Closes a pending adjustment as approved (with its entry) or rejected.
pub async fn decide(tx: &mut Tx<'_>, a: &Adjustment) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE ledger_adjustments SET status = $2::ledger_adjustment_status, decided_by = $3, \
         decision_note = $4, entry_id = $5, decided_at = $6 WHERE id = $1 AND status = 'pending'",
    )
    .bind(a.id)
    .bind(a.status.label())
    .bind(a.decided_by)
    .bind(a.decision_note.as_deref())
    .bind(a.entry_id)
    .bind(a.decided_at)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}
