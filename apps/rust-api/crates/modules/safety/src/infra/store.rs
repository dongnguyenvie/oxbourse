//! Postgres implementation of [`Repository`] and [`ModerationRepository`].

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, first, uuids};
use oxb_mod_safety_port::{
    ModerationCounts, ModerationFlag, ModerationReport, ModerationSnapshot, ModerationTargetStat,
};
use serde_json::Value;
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::{Query, QueryAs};

use crate::app::{Export, ExportBlock, ExportReport, ModerationRepository, Repository};
use crate::domain::{Block, Report, ReportSnapshot, UserFlag};

/// Postgres implementation of the repositories. Stateless: the connection comes in as a [`Conn`].
pub struct PgStore;

const REPORT_COLUMNS: &str = "id::text AS id, reporter_id::text AS reporter_id, \
    reported_id::text AS reported_id, COALESCE(reasons, '{}') AS reasons, details, context, \
    conversation_id::text AS conversation_id, status, priority, is_low_trust, resolution, \
    resolved_by_id::text AS resolved_by_id, resolved_at, created_at, updated_at";

const FLAG_COLUMNS: &str = "id::text AS id, user_id::text AS user_id, type, priority, details, \
    resolution, created_at, resolved_at, updated_at";

#[derive(sqlx::FromRow)]
struct ReportRow {
    id: String,
    reporter_id: String,
    reported_id: String,
    reasons: Vec<String>,
    details: Option<String>,
    context: String,
    conversation_id: Option<String>,
    status: String,
    priority: String,
    is_low_trust: bool,
    resolution: Option<String>,
    resolved_by_id: Option<String>,
    resolved_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ReportRow> for Report {
    fn from(r: ReportRow) -> Self {
        Self {
            id: r.id,
            reporter_id: r.reporter_id,
            reported_id: r.reported_id,
            reasons: r.reasons,
            details: r.details,
            context: r.context,
            conversation_id: r.conversation_id,
            status: r.status,
            priority: r.priority,
            is_low_trust: r.is_low_trust,
            resolution: r.resolution,
            resolved_by_id: r.resolved_by_id,
            resolved_at: r.resolved_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

impl From<ReportRow> for ModerationReport {
    fn from(r: ReportRow) -> Self {
        Self {
            id: r.id,
            reporter_id: r.reporter_id,
            reported_id: r.reported_id,
            reasons: r.reasons,
            details: r.details,
            context: r.context,
            conversation_id: r.conversation_id,
            status: r.status,
            priority: r.priority,
            is_low_trust: r.is_low_trust,
            resolution: r.resolution,
            resolved_by_id: r.resolved_by_id,
            resolved_at: r.resolved_at,
            created_at: r.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct FlagRow {
    id: String,
    user_id: String,
    r#type: String,
    priority: String,
    details: Option<Value>,
    resolution: Option<String>,
    created_at: DateTime<Utc>,
    resolved_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
}

impl From<FlagRow> for UserFlag {
    fn from(r: FlagRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            r#type: r.r#type,
            priority: r.priority,
            details: r.details,
            resolution: r.resolution,
            created_at: r.created_at,
            resolved_at: r.resolved_at,
            updated_at: r.updated_at,
        }
    }
}

impl From<FlagRow> for ModerationFlag {
    fn from(r: FlagRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            r#type: r.r#type,
            priority: r.priority,
            details: r.details,
            resolution: r.resolution,
            created_at: r.created_at,
            resolved_at: r.resolved_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct SnapshotRow {
    id: String,
    report_id: String,
    profile_snapshot: Option<Value>,
    chat_snapshot: Option<Value>,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct ExportBlockRow {
    blocked_id: String,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct ExportReportRow {
    reported_id: String,
    reasons: Vec<String>,
    details: Option<String>,
    context: String,
    status: String,
    created_at: DateTime<Utc>,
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

/// The first column of every row, as text.
async fn strings(
    conn: Conn<'_>,
    q: QueryAs<'_, sqlx::Postgres, (String,), PgArguments>,
) -> Result<Vec<String>, DbError> {
    Ok(all(conn, q).await?.into_iter().map(|r| r.0).collect())
}

async fn number(
    conn: Conn<'_>,
    q: QueryAs<'_, sqlx::Postgres, (i64,), PgArguments>,
) -> Result<i64, DbError> {
    Ok(first(conn, q).await?.map_or(0, |r| r.0))
}

/// A fresh [`Conn`] on the same connection, for a method that runs several statements.
fn re<'a>(conn: &'a mut Conn<'_>) -> Conn<'a> {
    match conn {
        Conn::Pool(p) => Conn::Pool(p),
        Conn::Tx(t) => Conn::Tx(t),
    }
}

fn open_statuses() -> Vec<String> {
    crate::domain::constants::OPEN_REPORT_STATUSES
        .iter()
        .map(|s| s.as_str().to_string())
        .collect()
}

#[async_trait]
impl Repository for PgStore {
    async fn create_block(&self, conn: Conn<'_>, b: &Block) -> Result<bool, DbError> {
        Ok(exec(
            conn,
            sqlx::query(
                "INSERT INTO blocks (id, blocker_id, blocked_id, created_at) \
                 VALUES ($1::uuid, $2::uuid, $3::uuid, $4) ON CONFLICT DO NOTHING",
            )
            .bind(&b.id)
            .bind(&b.blocker_id)
            .bind(&b.blocked_id)
            .bind(b.created_at),
        )
        .await?
            > 0)
    }

    async fn blocked_among(
        &self,
        conn: Conn<'_>,
        viewer_id: &str,
        ids: &[String],
    ) -> Result<Vec<String>, DbError> {
        strings(
            conn,
            sqlx::query_as(
                "SELECT blocked_id::text FROM blocks WHERE blocker_id = $1::uuid \
                 AND blocked_id = ANY($2::uuid[]) \
                 UNION SELECT blocker_id::text FROM blocks WHERE blocked_id = $1::uuid \
                 AND blocker_id = ANY($2::uuid[])",
            )
            .bind(viewer_id)
            .bind(uuids(ids)),
        )
        .await
    }

    async fn blocked_ids(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<String>, DbError> {
        strings(
            conn,
            sqlx::query_as(
                "SELECT blocked_id::text FROM blocks WHERE blocker_id = $1::uuid \
                 UNION SELECT blocker_id::text FROM blocks WHERE blocked_id = $1::uuid",
            )
            .bind(user_id),
        )
        .await
    }

    async fn is_blocked(&self, conn: Conn<'_>, a: &str, b: &str) -> Result<bool, DbError> {
        Ok(number(
            conn,
            sqlx::query_as(
                "SELECT count(*) FROM blocks WHERE (blocker_id = $1::uuid AND blocked_id = $2::uuid) \
                 OR (blocker_id = $2::uuid AND blocked_id = $1::uuid)",
            )
            .bind(a)
            .bind(b),
        )
        .await?
            > 0)
    }

    async fn delete_blocks_of(&self, conn: Conn<'_>, user_id: &str) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query("DELETE FROM blocks WHERE blocker_id = $1::uuid OR blocked_id = $1::uuid")
                .bind(user_id),
        )
        .await
        .map(|_| ())
    }

    async fn open_report(
        &self,
        conn: Conn<'_>,
        reporter_id: &str,
        reported_id: &str,
        since: DateTime<Utc>,
    ) -> Result<Option<Report>, DbError> {
        let sql = format!(
            "SELECT {REPORT_COLUMNS} FROM reports WHERE reporter_id = $1::uuid \
             AND reported_id = $2::uuid AND status = ANY($3) AND created_at >= $4 \
             ORDER BY created_at DESC LIMIT 1"
        );
        let row: Option<ReportRow> = first(
            conn,
            sqlx::query_as(&sql)
                .bind(reporter_id)
                .bind(reported_id)
                .bind(open_statuses())
                .bind(since),
        )
        .await?;
        Ok(row.map(Into::into))
    }

    async fn create_report(&self, conn: Conn<'_>, r: &Report) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "INSERT INTO reports (id, reporter_id, reported_id, reasons, details, context, \
                 conversation_id, status, priority, is_low_trust, created_at, updated_at) \
                 VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7::uuid, $8, $9, $10, $11, $12)",
            )
            .bind(&r.id)
            .bind(&r.reporter_id)
            .bind(&r.reported_id)
            .bind(&r.reasons)
            .bind(&r.details)
            .bind(&r.context)
            .bind(&r.conversation_id)
            .bind(&r.status)
            .bind(&r.priority)
            .bind(r.is_low_trust)
            .bind(r.created_at)
            .bind(r.updated_at),
        )
        .await
        .map(|_| ())
    }

    async fn update_report(&self, conn: Conn<'_>, r: &Report) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "UPDATE reports SET reasons = $2, details = $3, conversation_id = $4::uuid, \
                 priority = $5, updated_at = $6 WHERE id = $1::uuid",
            )
            .bind(&r.id)
            .bind(&r.reasons)
            .bind(&r.details)
            .bind(&r.conversation_id)
            .bind(&r.priority)
            .bind(r.updated_at),
        )
        .await
        .map(|_| ())
    }

    async fn create_snapshot(&self, conn: Conn<'_>, s: &ReportSnapshot) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "INSERT INTO report_snapshots (id, report_id, profile_snapshot, chat_snapshot, \
                 created_at) VALUES ($1::uuid, $2::uuid, $3, $4, $5)",
            )
            .bind(&s.id)
            .bind(&s.report_id)
            .bind(&s.profile_snapshot)
            .bind(&s.chat_snapshot)
            .bind(s.created_at),
        )
        .await
        .map(|_| ())
    }

    async fn dismissed_as_not_a_violation(
        &self,
        conn: Conn<'_>,
        reporter_id: &str,
        since: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        number(
            conn,
            sqlx::query_as(
                "SELECT count(*) FROM reports WHERE reporter_id = $1::uuid \
                 AND resolution = 'NOT_A_VIOLATION' AND resolved_at >= $2",
            )
            .bind(reporter_id)
            .bind(since),
        )
        .await
    }

    async fn trusted_open_reporters(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
        since: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        number(
            conn,
            sqlx::query_as(
                "SELECT count(DISTINCT reporter_id) FROM reports WHERE reported_id = $1::uuid \
                 AND status = ANY($2) AND is_low_trust = false AND created_at >= $3 \
                 AND (resolution IS NULL OR resolution <> 'NOT_A_VIOLATION')",
            )
            .bind(reported_id)
            .bind(open_statuses())
            .bind(since),
        )
        .await
    }

    async fn raise_open_reports_to_urgent(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "UPDATE reports SET priority = 'URGENT', updated_at = $3 \
                 WHERE reported_id = $1::uuid AND status = ANY($2)",
            )
            .bind(reported_id)
            .bind(open_statuses())
            .bind(at),
        )
        .await
        .map(|_| ())
    }

    async fn open_flag(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        typ: &str,
    ) -> Result<Option<UserFlag>, DbError> {
        let sql = format!(
            "SELECT {FLAG_COLUMNS} FROM user_flags WHERE user_id = $1::uuid AND type = $2 \
             AND resolved_at IS NULL LIMIT 1"
        );
        let row: Option<FlagRow> =
            first(conn, sqlx::query_as(&sql).bind(user_id).bind(typ)).await?;
        Ok(row.map(Into::into))
    }

    async fn has_open_flag(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        typ: &str,
    ) -> Result<bool, DbError> {
        Ok(number(
            conn,
            sqlx::query_as(
                "SELECT count(*) FROM user_flags WHERE user_id = $1::uuid AND type = $2 \
                 AND resolved_at IS NULL",
            )
            .bind(user_id)
            .bind(typ),
        )
        .await?
            > 0)
    }

    async fn create_flag(&self, conn: Conn<'_>, f: &UserFlag) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "INSERT INTO user_flags (id, user_id, type, priority, details, created_at, \
                 updated_at) VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7)",
            )
            .bind(&f.id)
            .bind(&f.user_id)
            .bind(&f.r#type)
            .bind(&f.priority)
            .bind(&f.details)
            .bind(f.created_at)
            .bind(f.updated_at),
        )
        .await
        .map(|_| ())
    }

    async fn set_flag_priority(
        &self,
        conn: Conn<'_>,
        flag_id: &str,
        priority: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query("UPDATE user_flags SET priority = $2, updated_at = $3 WHERE id = $1::uuid")
                .bind(flag_id)
                .bind(priority)
                .bind(at),
        )
        .await
        .map(|_| ())
    }

    async fn resolve_flag(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        typ: &str,
        resolution: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Ok(exec(
            conn,
            sqlx::query(
                "UPDATE user_flags SET resolved_at = $4, resolution = $3, updated_at = $4 \
                 WHERE user_id = $1::uuid AND type = $2 AND resolved_at IS NULL",
            )
            .bind(user_id)
            .bind(typ)
            .bind(resolution)
            .bind(at),
        )
        .await?
            > 0)
    }

    async fn auto_hidden_ids(&self, conn: Conn<'_>) -> Result<Vec<String>, DbError> {
        strings(
            conn,
            sqlx::query_as(
                "SELECT user_id::text FROM user_flags WHERE type = 'AUTO_HIDDEN' \
                 AND resolved_at IS NULL",
            ),
        )
        .await
    }

    async fn export(&self, mut conn: Conn<'_>, user_id: &str) -> Result<Export, DbError> {
        let blocks: Vec<ExportBlockRow> = all(
            re(&mut conn),
            sqlx::query_as(
                "SELECT blocked_id::text AS blocked_id, created_at FROM blocks \
                 WHERE blocker_id = $1::uuid ORDER BY created_at ASC",
            )
            .bind(user_id),
        )
        .await?;
        let reports: Vec<ExportReportRow> = all(
            conn,
            sqlx::query_as(
                "SELECT reported_id::text AS reported_id, COALESCE(reasons, '{}') AS reasons, \
                 details, context, status, created_at FROM reports \
                 WHERE reporter_id = $1::uuid ORDER BY created_at ASC",
            )
            .bind(user_id),
        )
        .await?;
        Ok(Export {
            blocks: blocks
                .into_iter()
                .map(|b| ExportBlock {
                    blocked_id: b.blocked_id,
                    at: b.created_at,
                })
                .collect(),
            reports: reports
                .into_iter()
                .map(|r| ExportReport {
                    reported_id: r.reported_id,
                    reasons: r.reasons,
                    details: r.details,
                    context: r.context,
                    status: r.status,
                    at: r.created_at,
                })
                .collect(),
        })
    }
}

/// The report queue order of MOD-31.
const REPORT_QUEUE_ORDER: &str = "EXISTS (SELECT 1 FROM user_flags f WHERE f.user_id = reports.reported_id \
    AND f.type = 'AUTO_HIDDEN' AND f.resolved_at IS NULL) DESC, (priority = 'URGENT') DESC, \
    (SELECT count(*) FROM reports o WHERE o.reported_id = reports.reported_id \
    AND o.status IN ('OPEN','IN_REVIEW')) DESC, reports.is_low_trust ASC, reports.created_at ASC, reports.id ASC";

fn reports(rows: Vec<ReportRow>) -> Vec<ModerationReport> {
    rows.into_iter().map(Into::into).collect()
}

fn flags(rows: Vec<FlagRow>) -> Vec<ModerationFlag> {
    rows.into_iter().map(Into::into).collect()
}

#[async_trait]
impl ModerationRepository for PgStore {
    async fn report_queue(
        &self,
        conn: Conn<'_>,
        statuses: &[String],
        reason: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<ModerationReport>, DbError> {
        let sql = format!(
            "SELECT {REPORT_COLUMNS} FROM reports WHERE status = ANY($1) \
             AND ($2 = '' OR $2 = ANY(reasons)) ORDER BY {REPORT_QUEUE_ORDER} OFFSET $3 LIMIT $4"
        );
        Ok(reports(
            all(
                conn,
                sqlx::query_as(&sql)
                    .bind(statuses.to_vec())
                    .bind(reason)
                    .bind(offset)
                    .bind(limit),
            )
            .await?,
        ))
    }

    async fn report_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
    ) -> Result<Option<ModerationReport>, DbError> {
        let sql = format!("SELECT {REPORT_COLUMNS} FROM reports WHERE id = $1::uuid");
        let row: Option<ReportRow> = first(conn, sqlx::query_as(&sql).bind(id)).await?;
        Ok(row.map(Into::into))
    }

    async fn reports_of_target(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
        except_id: &str,
        limit: i64,
    ) -> Result<Vec<ModerationReport>, DbError> {
        let sql = format!(
            "SELECT {REPORT_COLUMNS} FROM reports WHERE reported_id = $1::uuid \
             AND id <> $2::uuid ORDER BY created_at DESC LIMIT $3"
        );
        Ok(reports(
            all(
                conn,
                sqlx::query_as(&sql)
                    .bind(reported_id)
                    .bind(except_id)
                    .bind(limit),
            )
            .await?,
        ))
    }

    async fn reports_about_members(
        &self,
        conn: Conn<'_>,
        user_ids: &[String],
        per_member: i64,
    ) -> Result<Vec<ModerationReport>, DbError> {
        let sql = format!(
            "SELECT {REPORT_COLUMNS} FROM (SELECT reports.*, row_number() OVER \
             (PARTITION BY reported_id ORDER BY created_at DESC) AS rn FROM reports \
             WHERE reported_id = ANY($1::uuid[])) r WHERE r.rn <= $2 \
             ORDER BY r.reported_id, r.created_at DESC"
        );
        Ok(reports(
            all(
                conn,
                sqlx::query_as(&sql).bind(uuids(user_ids)).bind(per_member),
            )
            .await?,
        ))
    }

    async fn reports_by(
        &self,
        conn: Conn<'_>,
        reporter_id: &str,
        limit: i64,
    ) -> Result<Vec<ModerationReport>, DbError> {
        let sql = format!(
            "SELECT {REPORT_COLUMNS} FROM reports WHERE reporter_id = $1::uuid \
             ORDER BY created_at DESC LIMIT $2"
        );
        Ok(reports(
            all(conn, sqlx::query_as(&sql).bind(reporter_id).bind(limit)).await?,
        ))
    }

    async fn open_reports_of_target(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
    ) -> Result<Vec<ModerationReport>, DbError> {
        let sql = format!(
            "SELECT {REPORT_COLUMNS} FROM reports WHERE reported_id = $1::uuid AND status = ANY($2)"
        );
        Ok(reports(
            all(
                conn,
                sqlx::query_as(&sql).bind(reported_id).bind(open_statuses()),
            )
            .await?,
        ))
    }

    async fn close_reports(
        &self,
        conn: Conn<'_>,
        ids: &[String],
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "UPDATE reports SET status = $2, resolution = $3, resolved_by_id = $4::uuid, \
                 resolved_at = $5, updated_at = $5 WHERE id = ANY($1::uuid[])",
            )
            .bind(uuids(ids))
            .bind(status)
            .bind(resolution)
            .bind(actor_id)
            .bind(at),
        )
        .await
        .map(|_| ())
    }

    async fn close_report(
        &self,
        conn: Conn<'_>,
        id: &str,
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Ok(exec(
            conn,
            sqlx::query(
                "UPDATE reports SET status = $2, resolution = $3, resolved_by_id = $4::uuid, \
                 resolved_at = $5, updated_at = $5 WHERE id = $1::uuid AND status = ANY($6)",
            )
            .bind(id)
            .bind(status)
            .bind(resolution)
            .bind(actor_id)
            .bind(at)
            .bind(open_statuses()),
        )
        .await?
            > 0)
    }

    async fn count_open_reports(&self, conn: Conn<'_>, reported_id: &str) -> Result<i64, DbError> {
        number(
            conn,
            sqlx::query_as(
                "SELECT count(*) FROM reports WHERE reported_id = $1::uuid AND status = ANY($2)",
            )
            .bind(reported_id)
            .bind(open_statuses()),
        )
        .await
    }

    async fn target_stats(
        &self,
        mut conn: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, ModerationTargetStat>, DbError> {
        let mut out: HashMap<String, ModerationTargetStat> = HashMap::new();
        let counts: Vec<(String, i64)> = all(
            re(&mut conn),
            sqlx::query_as(
                "SELECT reported_id::text, count(*) FROM reports \
                 WHERE reported_id = ANY($1::uuid[]) AND status = ANY($2) GROUP BY reported_id",
            )
            .bind(uuids(ids))
            .bind(open_statuses()),
        )
        .await?;
        for (id, n) in counts {
            out.entry(id).or_default().open_reports = n;
        }
        let hidden = strings(
            conn,
            sqlx::query_as(
                "SELECT user_id::text FROM user_flags WHERE user_id = ANY($1::uuid[]) \
                 AND type = 'AUTO_HIDDEN' AND resolved_at IS NULL",
            )
            .bind(uuids(ids)),
        )
        .await?;
        for id in hidden {
            out.entry(id).or_default().auto_hidden = true;
        }
        Ok(out)
    }

    async fn reporters_between(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError> {
        strings(
            conn,
            sqlx::query_as(
                "SELECT reporter_id::text FROM reports WHERE created_at >= $1 AND created_at < $2",
            )
            .bind(start)
            .bind(end),
        )
        .await
    }

    async fn reported_user_of(
        &self,
        conn: Conn<'_>,
        report_id: &str,
    ) -> Result<Option<String>, DbError> {
        Ok(first(
            conn,
            sqlx::query_as::<_, (String,)>(
                "SELECT reported_id::text FROM reports WHERE id = $1::uuid",
            )
            .bind(report_id),
        )
        .await?
        .map(|r| r.0))
    }

    async fn flagged_among(&self, conn: Conn<'_>, ids: &[String]) -> Result<Vec<String>, DbError> {
        strings(
            conn,
            sqlx::query_as(
                "SELECT DISTINCT user_id::text FROM user_flags WHERE user_id = ANY($1::uuid[]) \
                 AND resolved_at IS NULL",
            )
            .bind(uuids(ids)),
        )
        .await
    }

    async fn open_reported_among(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<Vec<String>, DbError> {
        strings(
            conn,
            sqlx::query_as(
                "SELECT DISTINCT reported_id::text FROM reports \
                 WHERE reported_id = ANY($1::uuid[]) AND status = 'OPEN'",
            )
            .bind(uuids(ids)),
        )
        .await
    }

    async fn snapshots(
        &self,
        conn: Conn<'_>,
        report_id: &str,
    ) -> Result<Vec<ModerationSnapshot>, DbError> {
        let rows: Vec<SnapshotRow> = all(
            conn,
            sqlx::query_as(
                "SELECT id::text AS id, report_id::text AS report_id, profile_snapshot, \
                 chat_snapshot, created_at FROM report_snapshots WHERE report_id = $1::uuid \
                 ORDER BY created_at ASC",
            )
            .bind(report_id),
        )
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| ModerationSnapshot {
                id: r.id,
                report_id: r.report_id,
                profile_snapshot: r.profile_snapshot,
                chat_snapshot: r.chat_snapshot,
                created_at: r.created_at,
            })
            .collect())
    }

    async fn evidence_counts(
        &self,
        conn: Conn<'_>,
        report_ids: &[String],
    ) -> Result<HashMap<String, i64>, DbError> {
        let rows: Vec<(String, i64)> = all(
            conn,
            sqlx::query_as(
                "SELECT report_id::text, count(*) FROM report_snapshots \
                 WHERE report_id = ANY($1::uuid[]) GROUP BY report_id",
            )
            .bind(uuids(report_ids)),
        )
        .await?;
        Ok(rows.into_iter().collect())
    }

    async fn flag_queue(
        &self,
        conn: Conn<'_>,
        typ: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<ModerationFlag>, DbError> {
        let sql = format!(
            "SELECT {FLAG_COLUMNS} FROM user_flags WHERE resolved_at IS NULL \
             AND ($1 = '' OR type = $1) ORDER BY user_flags.priority DESC, user_flags.created_at ASC, user_flags.id ASC \
             OFFSET $2 LIMIT $3"
        );
        Ok(flags(
            all(
                conn,
                sqlx::query_as(&sql).bind(typ).bind(offset).bind(limit),
            )
            .await?,
        ))
    }

    async fn flag_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
    ) -> Result<Option<ModerationFlag>, DbError> {
        let sql = format!("SELECT {FLAG_COLUMNS} FROM user_flags WHERE id = $1::uuid");
        let row: Option<FlagRow> = first(conn, sqlx::query_as(&sql).bind(id)).await?;
        Ok(row.map(Into::into))
    }

    async fn flags_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<ModerationFlag>, DbError> {
        let sql = format!(
            "SELECT {FLAG_COLUMNS} FROM user_flags WHERE user_id = $1::uuid \
             ORDER BY created_at DESC LIMIT $2"
        );
        Ok(flags(
            all(conn, sqlx::query_as(&sql).bind(user_id).bind(limit)).await?,
        ))
    }

    async fn resolve_flag_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
        resolution: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "UPDATE user_flags SET resolved_at = $3, resolution = $2, updated_at = $3 \
                 WHERE id = $1::uuid AND resolved_at IS NULL",
            )
            .bind(id)
            .bind(resolution)
            .bind(at),
        )
        .await
        .map(|_| ())
    }

    async fn counts(&self, mut conn: Conn<'_>) -> Result<ModerationCounts, DbError> {
        let by: Vec<(String, i64)> = all(
            re(&mut conn),
            sqlx::query_as("SELECT status, count(*) FROM reports GROUP BY status"),
        )
        .await?;
        let auto_hidden = number(
            re(&mut conn),
            sqlx::query_as(
                "SELECT count(*) FROM user_flags WHERE type = 'AUTO_HIDDEN' AND resolved_at IS NULL",
            ),
        )
        .await?;
        let open_flags = number(
            re(&mut conn),
            sqlx::query_as("SELECT count(*) FROM user_flags WHERE resolved_at IS NULL"),
        )
        .await?;
        let oldest: Option<(DateTime<Utc>,)> = first(
            conn,
            sqlx::query_as(
                "SELECT created_at FROM reports WHERE status = ANY($1) \
                 ORDER BY created_at ASC LIMIT 1",
            )
            .bind(open_statuses()),
        )
        .await?;
        Ok(ModerationCounts {
            reports_by_status: by.into_iter().collect(),
            oldest_open_report_at: oldest.map(|o| o.0),
            auto_hidden,
            open_flags,
        })
    }
}
