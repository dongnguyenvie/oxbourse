//! Postgres implementation of [`Repository`].

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{EntitlementStatus, StoreTransactionStatus};
use oxb_kernel_db::{Conn, DbError, first, uuids};
use oxb_mod_subscriptions_port::{ExportEntitlement, ExportTransaction, SubscriptionsExport};
use serde_json::Value;
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::{Query, QueryAs};

use crate::app::{PlanCount, PlanRow, Repository, RevenueRow};
use crate::domain::{Entitlement, StoreNotification, StoreTransaction};

/// Postgres implementation of the repository. Stateless: the connection comes in as a [`Conn`].
pub struct PgStore;

const TX_COLUMNS: &str = "id::text AS id, user_id::text AS user_id, store, product_id, \
    original_transaction_id, transaction_id, environment, purchased_at, expires_at, auto_renew, \
    status, revoked_at, is_trial, offer_type, payload, created_at, updated_at";

const ENT_COLUMNS: &str = "id::text AS id, user_id::text AS user_id, plan, \
    transaction_id::text AS transaction_id, source, starts_at, expires_at, status, created_at, \
    updated_at";

const NOTIFICATION_COLUMNS: &str = "id::text AS id, store, notification_id, type, subtype, \
    payload, received_at, processed_at, created_at";

/// The current entitlement statuses.
fn current() -> Vec<String> {
    [EntitlementStatus::Active, EntitlementStatus::Grace]
        .iter()
        .map(|s| s.as_str().to_string())
        .collect()
}

#[derive(sqlx::FromRow)]
struct TxRow {
    id: String,
    user_id: String,
    store: String,
    product_id: String,
    original_transaction_id: String,
    transaction_id: String,
    environment: String,
    purchased_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    auto_renew: bool,
    status: String,
    revoked_at: Option<DateTime<Utc>>,
    is_trial: bool,
    offer_type: Option<String>,
    payload: Value,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<TxRow> for StoreTransaction {
    fn from(r: TxRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            store: r.store,
            product_id: r.product_id,
            original_transaction_id: r.original_transaction_id,
            transaction_id: r.transaction_id,
            environment: r.environment,
            purchased_at: r.purchased_at,
            expires_at: r.expires_at,
            auto_renew: r.auto_renew,
            status: r.status,
            revoked_at: r.revoked_at,
            is_trial: r.is_trial,
            offer_type: r.offer_type,
            payload: r.payload,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct EntRow {
    id: String,
    user_id: String,
    plan: String,
    transaction_id: Option<String>,
    source: String,
    starts_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<EntRow> for Entitlement {
    fn from(r: EntRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            plan: r.plan,
            transaction_id: r.transaction_id,
            source: r.source,
            starts_at: r.starts_at,
            expires_at: r.expires_at,
            status: r.status,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct NotificationRow {
    id: String,
    store: String,
    notification_id: String,
    r#type: String,
    subtype: Option<String>,
    payload: Value,
    received_at: DateTime<Utc>,
    processed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<NotificationRow> for StoreNotification {
    fn from(r: NotificationRow) -> Self {
        Self {
            id: r.id,
            store: r.store,
            notification_id: r.notification_id,
            r#type: r.r#type,
            subtype: r.subtype,
            payload: r.payload,
            received_at: r.received_at,
            processed_at: r.processed_at,
            created_at: r.created_at,
        }
    }
}

type Q<'q> = Query<'q, sqlx::Postgres, PgArguments>;

/// Runs a statement; returns the rows affected.
async fn exec(conn: Conn<'_>, q: Q<'_>) -> Result<u64, DbError> {
    let mut guard = conn.acquire().await?;
    Ok(q.execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?
        .rows_affected())
}

/// Every row of a typed query.
async fn all<'q, T>(
    conn: Conn<'_>,
    q: QueryAs<'q, sqlx::Postgres, T, PgArguments>,
) -> Result<Vec<T>, DbError>
where
    T: for<'r> sqlx::FromRow<'r, PgRow> + Send + Unpin,
{
    let mut guard = conn.acquire().await?;
    q.fetch_all(&mut *guard).await.map_err(DbError::from_sqlx)
}

/// A fresh [`Conn`] on the same connection, for a method that runs several statements.
fn re<'a>(conn: &'a mut Conn<'_>) -> Conn<'a> {
    match conn {
        Conn::Pool(p) => Conn::Pool(p),
        Conn::Tx(t) => Conn::Tx(t),
    }
}

#[async_trait]
impl Repository for PgStore {
    async fn transaction_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
    ) -> Result<Option<StoreTransaction>, DbError> {
        let sql =
            format!("SELECT {TX_COLUMNS} FROM store_transactions WHERE id = $1::uuid LIMIT 1");
        Ok(first(conn, sqlx::query_as::<_, TxRow>(&sql).bind(id))
            .await?
            .map(Into::into))
    }

    async fn transaction_by_original(
        &self,
        conn: Conn<'_>,
        store: &str,
        original_id: &str,
    ) -> Result<Option<StoreTransaction>, DbError> {
        let sql = format!(
            "SELECT {TX_COLUMNS} FROM store_transactions \
             WHERE store = $1 AND original_transaction_id = $2 LIMIT 1"
        );
        Ok(first(
            conn,
            sqlx::query_as::<_, TxRow>(&sql)
                .bind(store)
                .bind(original_id),
        )
        .await?
        .map(Into::into))
    }

    async fn create_transaction(
        &self,
        conn: Conn<'_>,
        t: &StoreTransaction,
    ) -> Result<(), DbError> {
        let q = sqlx::query(
            "INSERT INTO store_transactions (id, user_id, store, product_id, \
             original_transaction_id, transaction_id, environment, purchased_at, expires_at, \
             auto_renew, status, revoked_at, is_trial, offer_type, payload, created_at, updated_at) \
             VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, \
             $16, $17)",
        )
        .bind(&t.id)
        .bind(&t.user_id)
        .bind(&t.store)
        .bind(&t.product_id)
        .bind(&t.original_transaction_id)
        .bind(&t.transaction_id)
        .bind(&t.environment)
        .bind(t.purchased_at)
        .bind(t.expires_at)
        .bind(t.auto_renew)
        .bind(&t.status)
        .bind(t.revoked_at)
        .bind(t.is_trial)
        .bind(&t.offer_type)
        .bind(&t.payload)
        .bind(t.created_at)
        .bind(t.updated_at);
        exec(conn, q).await.map(|_| ())
    }

    async fn update_transaction(
        &self,
        conn: Conn<'_>,
        t: &StoreTransaction,
    ) -> Result<(), DbError> {
        let q = sqlx::query(
            "UPDATE store_transactions SET product_id = $2, transaction_id = $3, environment = $4, \
             purchased_at = $5, expires_at = $6, auto_renew = $7, status = $8, revoked_at = $9, \
             is_trial = $10, offer_type = $11, payload = $12, updated_at = $13 \
             WHERE id = $1::uuid",
        )
        .bind(&t.id)
        .bind(&t.product_id)
        .bind(&t.transaction_id)
        .bind(&t.environment)
        .bind(t.purchased_at)
        .bind(t.expires_at)
        .bind(t.auto_renew)
        .bind(&t.status)
        .bind(t.revoked_at)
        .bind(t.is_trial)
        .bind(&t.offer_type)
        .bind(&t.payload)
        .bind(t.updated_at);
        exec(conn, q).await.map(|_| ())
    }

    async fn expire_transaction(
        &self,
        mut conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            re(&mut conn),
            sqlx::query(
                "UPDATE store_transactions SET status = $2, updated_at = $3 WHERE id = $1::uuid",
            )
            .bind(id)
            .bind(StoreTransactionStatus::Expired.as_str())
            .bind(now),
        )
        .await?;
        exec(
            conn,
            sqlx::query(
                "UPDATE entitlements SET status = $2, updated_at = $3 \
                 WHERE transaction_id = $1::uuid AND status = ANY($4) AND expires_at <= $3",
            )
            .bind(id)
            .bind(EntitlementStatus::Expired.as_str())
            .bind(now)
            .bind(current()),
        )
        .await
        .map(|_| ())
    }

    async fn end_transaction(
        &self,
        mut conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            re(&mut conn),
            sqlx::query(
                "UPDATE store_transactions SET status = $2, auto_renew = false, updated_at = $3 \
                 WHERE id = $1::uuid",
            )
            .bind(id)
            .bind(StoreTransactionStatus::Expired.as_str())
            .bind(now),
        )
        .await?;
        exec(
            conn,
            sqlx::query(
                "UPDATE entitlements SET status = $2, expires_at = $3, updated_at = $3 \
                 WHERE transaction_id = $1::uuid AND status = ANY($4)",
            )
            .bind(id)
            .bind(EntitlementStatus::Expired.as_str())
            .bind(now)
            .bind(current()),
        )
        .await
        .map(|_| ())
    }

    async fn live_transactions(
        &self,
        conn: Conn<'_>,
        after_id: &str,
        limit: i64,
    ) -> Result<Vec<StoreTransaction>, DbError> {
        let live: Vec<String> = [
            StoreTransactionStatus::Active,
            StoreTransactionStatus::Grace,
            StoreTransactionStatus::OnHold,
        ]
        .iter()
        .map(|s| s.as_str().to_string())
        .collect();
        let sql = format!(
            "SELECT {TX_COLUMNS} FROM store_transactions \
             WHERE status = ANY($1) AND ($2 = '' OR id > $2::uuid) ORDER BY store_transactions.id ASC LIMIT $3"
        );
        let q = sqlx::query_as::<_, TxRow>(&sql)
            .bind(live)
            .bind(after_id)
            .bind(limit);
        Ok(all(conn, q).await?.into_iter().map(Into::into).collect())
    }

    async fn current_plans(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<PlanRow>, DbError> {
        let q = sqlx::query_as::<_, (String, DateTime<Utc>)>(
            "SELECT plan, expires_at FROM entitlements \
             WHERE user_id = $1::uuid AND status = ANY($2) AND expires_at > $3",
        )
        .bind(user_id)
        .bind(current())
        .bind(now);
        Ok(all(conn, q)
            .await?
            .into_iter()
            .map(|(plan, expires_at)| PlanRow { plan, expires_at })
            .collect())
    }

    async fn current_entitlement(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        plan: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Option<Entitlement>, DbError> {
        let sql = format!(
            "SELECT {ENT_COLUMNS} FROM entitlements \
             WHERE user_id = $1::uuid AND status = ANY($2) AND expires_at > $3 \
             AND ($4::text IS NULL OR plan = $4) ORDER BY expires_at DESC LIMIT 1"
        );
        let q = sqlx::query_as::<_, EntRow>(&sql)
            .bind(user_id)
            .bind(current())
            .bind(now)
            .bind(plan);
        Ok(first(conn, q).await?.map(Into::into))
    }

    async fn upsert_store_entitlement(
        &self,
        conn: Conn<'_>,
        e: &Entitlement,
    ) -> Result<(), DbError> {
        let q = sqlx::query(
            "INSERT INTO entitlements (id, user_id, plan, transaction_id, source, starts_at, \
             expires_at, status, created_at, updated_at) \
             VALUES ($1::uuid, $2::uuid, $3, $4::uuid, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (transaction_id) DO UPDATE SET plan = EXCLUDED.plan, \
             expires_at = EXCLUDED.expires_at, status = EXCLUDED.status, \
             updated_at = EXCLUDED.updated_at",
        )
        .bind(&e.id)
        .bind(&e.user_id)
        .bind(&e.plan)
        .bind(&e.transaction_id)
        .bind(&e.source)
        .bind(e.starts_at)
        .bind(e.expires_at)
        .bind(&e.status)
        .bind(e.created_at)
        .bind(e.updated_at);
        exec(conn, q).await.map(|_| ())
    }

    async fn due_entitlements(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<Entitlement>, DbError> {
        let sql = format!(
            "SELECT {ENT_COLUMNS} FROM entitlements \
             WHERE status = ANY($1) AND expires_at <= $2 LIMIT $3"
        );
        let q = sqlx::query_as::<_, EntRow>(&sql)
            .bind(current())
            .bind(now)
            .bind(limit);
        Ok(all(conn, q).await?.into_iter().map(Into::into).collect())
    }

    async fn notification(
        &self,
        conn: Conn<'_>,
        store: &str,
        notification_id: &str,
    ) -> Result<Option<StoreNotification>, DbError> {
        let sql = format!(
            "SELECT {NOTIFICATION_COLUMNS} FROM store_notifications \
             WHERE store = $1 AND notification_id = $2 LIMIT 1"
        );
        let q = sqlx::query_as::<_, NotificationRow>(&sql)
            .bind(store)
            .bind(notification_id);
        Ok(first(conn, q).await?.map(Into::into))
    }

    async fn create_notification(
        &self,
        conn: Conn<'_>,
        n: &StoreNotification,
    ) -> Result<(), DbError> {
        let q = sqlx::query(
            "INSERT INTO store_notifications (id, store, notification_id, type, subtype, payload, \
             received_at, processed_at, created_at) \
             VALUES ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(&n.id)
        .bind(&n.store)
        .bind(&n.notification_id)
        .bind(&n.r#type)
        .bind(&n.subtype)
        .bind(&n.payload)
        .bind(n.received_at)
        .bind(n.processed_at)
        .bind(n.created_at);
        exec(conn, q).await.map(|_| ())
    }

    async fn mark_notification_processed(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let q = sqlx::query("UPDATE store_notifications SET processed_at = $2 WHERE id = $1::uuid")
            .bind(id)
            .bind(now);
        exec(conn, q).await.map(|_| ())
    }

    async fn purge(&self, mut conn: Conn<'_>, user_id: &str) -> Result<(), DbError> {
        exec(
            re(&mut conn),
            sqlx::query("DELETE FROM entitlements WHERE user_id = $1::uuid").bind(user_id),
        )
        .await?;
        exec(
            conn,
            sqlx::query("DELETE FROM store_transactions WHERE user_id = $1::uuid").bind(user_id),
        )
        .await
        .map(|_| ())
    }

    async fn export(
        &self,
        mut conn: Conn<'_>,
        user_id: &str,
    ) -> Result<SubscriptionsExport, DbError> {
        let sql = format!(
            "SELECT {TX_COLUMNS} FROM store_transactions WHERE user_id = $1::uuid \
             ORDER BY purchased_at ASC"
        );
        let txs = all(
            re(&mut conn),
            sqlx::query_as::<_, TxRow>(&sql).bind(user_id),
        )
        .await?;
        let sql = format!(
            "SELECT {ENT_COLUMNS} FROM entitlements WHERE user_id = $1::uuid \
             ORDER BY starts_at ASC"
        );
        let ents = all(conn, sqlx::query_as::<_, EntRow>(&sql).bind(user_id)).await?;
        Ok(SubscriptionsExport {
            transactions: txs
                .into_iter()
                .map(|t| ExportTransaction {
                    store: t.store,
                    product_id: t.product_id,
                    environment: t.environment,
                    purchased_at: t.purchased_at,
                    expires_at: t.expires_at,
                    auto_renew: t.auto_renew,
                    status: t.status,
                    revoked_at: t.revoked_at,
                })
                .collect(),
            entitlements: ents
                .into_iter()
                .map(|e| ExportEntitlement {
                    plan: e.plan,
                    starts_at: e.starts_at,
                    expires_at: e.expires_at,
                    status: e.status,
                })
                .collect(),
        })
    }

    async fn paid_among(
        &self,
        conn: Conn<'_>,
        ids: &[String],
        tier: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError> {
        let q = sqlx::query_as::<_, (String,)>(
            "SELECT DISTINCT user_id::text FROM entitlements \
             WHERE user_id = ANY($1::uuid[]) AND status = ANY($2) AND expires_at > $3 \
             AND ($4::text IS NULL OR plan = $4)",
        )
        .bind(uuids(ids))
        .bind(current())
        .bind(now)
        .bind(tier);
        Ok(all(conn, q).await?.into_iter().map(|r| r.0).collect())
    }

    async fn active_subscriptions(
        &self,
        conn: Conn<'_>,
        day_end: DateTime<Utc>,
    ) -> Result<Vec<PlanCount>, DbError> {
        let q = sqlx::query_as::<_, (String, i64)>(
            "SELECT plan, count(*)::int8 AS value \
             FROM ( \
                 SELECT DISTINCT ON (e.user_id) e.user_id, e.plan \
                 FROM entitlements e \
                 WHERE e.status <> 'REVOKED' AND e.starts_at < $1 AND e.expires_at >= $1 \
                 ORDER BY e.user_id, CASE e.plan WHEN 'PLATINUM' THEN 3 WHEN 'GOLD' THEN 2 \
                     WHEN 'PLUS' THEN 1 ELSE 0 END DESC \
             ) best \
             GROUP BY plan",
        )
        .bind(day_end);
        Ok(all(conn, q)
            .await?
            .into_iter()
            .map(|(plan, value)| PlanCount { plan, value })
            .collect())
    }

    async fn revenue(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<RevenueRow>, DbError> {
        let q = sqlx::query_as::<_, (String, Option<String>, Option<f64>, i64)>(
            "SELECT store, currency, sum(amount)::float8 AS value, count(*)::int8 AS count \
             FROM ( \
                 SELECT t.store, \
                     CASE WHEN t.store = 'APP_STORE' THEN t.payload->'transaction'->>'currency' \
                         ELSE t.payload->'purchase'->'lineItems'->0->'autoRenewingPlan'->'recurringPrice'->>'currencyCode' END AS currency, \
                     CASE WHEN t.store = 'APP_STORE' THEN (t.payload->'transaction'->>'price')::numeric / 1000 \
                         ELSE (t.payload->'purchase'->'lineItems'->0->'autoRenewingPlan'->'recurringPrice'->>'units')::numeric \
                             + coalesce((t.payload->'purchase'->'lineItems'->0->'autoRenewingPlan'->'recurringPrice'->>'nanos')::numeric, 0) / 1000000000 \
                     END AS amount \
                 FROM store_transactions t \
                 WHERE t.environment = 'PRODUCTION' AND t.status <> 'REVOKED' \
                     AND t.purchased_at >= $1 AND t.purchased_at < $2 \
             ) priced \
             GROUP BY store, currency, amount IS NULL",
        )
        .bind(start)
        .bind(end);
        Ok(all(conn, q)
            .await?
            .into_iter()
            .map(|(store, currency, value, count)| RevenueRow {
                store,
                currency,
                value,
                count,
            })
            .collect())
    }
}
