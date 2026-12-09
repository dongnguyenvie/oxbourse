//! `oxb_mod_futures` records its staff reads and reads the insurance fund from the ledger
//! (XAD-32, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Db, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::{AuditProvider, AuditRecorder};
use oxb_mod_futures::app::{Audit, Book, FundAsset, FundFlow, StaffAction};
use uuid::Uuid;

/// The admin `AuditProvider` as the futures module's [`Audit`].
pub struct FuturesAudit {
    audit: Arc<dyn AuditProvider>,
}

impl FuturesAudit {
    /// Wires the shared components.
    pub fn new(deps: &Deps) -> Self {
        Self {
            audit: Arc::new(AuditRecorder::new(deps.audit.clone(), deps.clock.clone())),
        }
    }
}

#[async_trait]
impl Audit for FuturesAudit {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError> {
        self.audit.record(tx, action).await
    }
}

/// The ledger's `insurance:<ASSET>` account of the futures wallet, read-only (RSK-21).
pub struct FuturesBook {
    db: Db,
}

impl FuturesBook {
    /// Wires the database handle: no query.
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
        }
    }

    /// The fund account of `asset`, absent before its first entry.
    async fn account(&self, asset: &FundAsset) -> Result<Option<Uuid>, AppError> {
        let mut conn = self.db.conn().acquire().await?;
        let row: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM ledger_accounts WHERE system_name = $1 AND asset_id = $2 \
             AND book = 'real' AND wallet_type = 'futures' AND sub_balance = 'available'",
        )
        .bind(format!("insurance:{}", asset.code))
        .bind(asset.id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(oxb_kernel_db::DbError::from_sqlx)?;
        Ok(row.map(|r| r.0))
    }
}

#[derive(sqlx::FromRow)]
struct FlowRow {
    id: Uuid,
    created_at: DateTime<Utc>,
    kind: String,
    reference: Option<String>,
    fund_delta: String,
    volume: String,
}

fn minor(text: &str) -> Result<i128, AppError> {
    text.parse::<i128>()
        .map_err(|_| AppError::internal(format!("ledger: bad amount {text}")))
}

#[async_trait]
impl Book for FuturesBook {
    async fn fund_balance(&self, asset: &FundAsset) -> Result<i128, AppError> {
        let Some(account) = self.account(asset).await? else {
            return Ok(0);
        };
        let mut conn = self.db.conn().acquire().await?;
        let row: Option<(String,)> =
            sqlx::query_as("SELECT balance::text FROM ledger_balances WHERE account_id = $1")
                .bind(account)
                .fetch_optional(&mut *conn)
                .await
                .map_err(oxb_kernel_db::DbError::from_sqlx)?;
        row.map_or(Ok(0), |r| minor(&r.0))
    }

    async fn fund_entries(
        &self,
        asset: &FundAsset,
        liquidations: bool,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Result<Vec<FundFlow>, AppError> {
        let account = self.account(asset).await?;
        if account.is_none() && !liquidations {
            return Ok(Vec::new());
        }
        let (at, id) = after.unzip();
        let mut conn = self.db.conn().acquire().await?;
        let rows: Vec<FlowRow> = sqlx::query_as(
            "SELECT e.id, e.created_at, e.kind::text AS kind, e.reference, \
             COALESCE(SUM(CASE WHEN p.account_id = $1 THEN \
                 CASE WHEN p.side = a.normal_side THEN p.amount ELSE -p.amount END \
                 ELSE 0 END), 0)::text AS fund_delta, \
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
        .bind(liquidations)
        .bind(at)
        .bind(id)
        .bind(limit)
        .fetch_all(&mut *conn)
        .await
        .map_err(oxb_kernel_db::DbError::from_sqlx)?;
        rows.into_iter()
            .map(|r| {
                Ok(FundFlow {
                    entry_id: r.id,
                    created_at: r.created_at,
                    kind: r.kind,
                    reference: r.reference,
                    fund_delta: minor(&r.fund_delta)?,
                    volume: minor(&r.volume)?,
                })
            })
            .collect()
    }
}
