//! The `photos` repository (ENG-593).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, first};

use crate::app::Repository;
use crate::domain::Photo;

/// Postgres implementation of [`Repository`]. Stateless.
pub struct PgPhotos;

/// Every column; ids are cast to text.
const COLUMNS: &str = "id::text AS id, user_id::text AS user_id, file_id::text AS file_id, \
    storage_key, bucket, position, width, height, content_type, size_bytes, created_at, \
    updated_at, deleted_at";

#[derive(sqlx::FromRow)]
struct PhotoRow {
    id: String,
    user_id: String,
    file_id: String,
    storage_key: String,
    bucket: String,
    position: i32,
    width: i32,
    height: i32,
    content_type: String,
    size_bytes: i32,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

impl From<PhotoRow> for Photo {
    fn from(r: PhotoRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            file_id: r.file_id,
            storage_key: r.storage_key,
            bucket: r.bucket,
            position: r.position,
            width: r.width,
            height: r.height,
            content_type: r.content_type,
            size_bytes: r.size_bytes,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        }
    }
}

type Query<'q> = sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>;

async fn exec(conn: Conn<'_>, q: Query<'_>) -> Result<u64, DbError> {
    let mut guard = conn.acquire().await?;
    let r = q.execute(&mut *guard).await.map_err(DbError::from_sqlx)?;
    Ok(r.rows_affected())
}

async fn rows(
    conn: Conn<'_>,
    q: sqlx::query::QueryAs<'_, sqlx::Postgres, PhotoRow, sqlx::postgres::PgArguments>,
) -> Result<Vec<Photo>, DbError> {
    let mut guard = conn.acquire().await?;
    let found = q.fetch_all(&mut *guard).await.map_err(DbError::from_sqlx)?;
    Ok(found.into_iter().map(Photo::from).collect())
}

#[async_trait]
impl Repository for PgPhotos {
    async fn lock(&self, conn: Conn<'_>, key: &str) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))").bind(key),
        )
        .await
        .map(|_| ())
    }

    async fn active_photos(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<Photo>, DbError> {
        rows(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM photos WHERE deleted_at IS NULL AND user_id = $1::uuid \
                 ORDER BY position ASC"
            ))
            .bind(user_id),
        )
        .await
    }

    async fn all_photos(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<Photo>, DbError> {
        rows(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM photos WHERE user_id = $1::uuid \
                 ORDER BY deleted_at ASC NULLS FIRST, position ASC"
            ))
            .bind(user_id),
        )
        .await
    }

    async fn count_active(&self, conn: Conn<'_>, user_id: &str) -> Result<i64, DbError> {
        let mut guard = conn.acquire().await?;
        let (n,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM photos WHERE deleted_at IS NULL AND user_id = $1::uuid",
        )
        .bind(user_id)
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(n)
    }

    async fn photo_by_file(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        file_id: &str,
    ) -> Result<Option<Photo>, DbError> {
        let row: Option<PhotoRow> = first(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM photos WHERE user_id = $1::uuid AND file_id = $2::uuid \
                 LIMIT 1"
            ))
            .bind(user_id)
            .bind(file_id),
        )
        .await?;
        Ok(row.map(Photo::from))
    }

    async fn live_photo(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        photo_id: &str,
    ) -> Result<Option<Photo>, DbError> {
        let row: Option<PhotoRow> = first(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM photos WHERE deleted_at IS NULL AND id = $1::uuid \
                 AND user_id = $2::uuid LIMIT 1"
            ))
            .bind(photo_id)
            .bind(user_id),
        )
        .await?;
        Ok(row.map(Photo::from))
    }

    async fn first_photos(
        &self,
        conn: Conn<'_>,
        user_ids: &[String],
    ) -> Result<Vec<Photo>, DbError> {
        rows(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM photos WHERE deleted_at IS NULL AND position = 0 \
                 AND user_id = ANY($1::uuid[])"
            ))
            .bind(user_ids),
        )
        .await
    }

    async fn create_photo(&self, conn: Conn<'_>, p: &Photo) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "INSERT INTO photos (id, user_id, file_id, storage_key, bucket, position, width, \
                 height, content_type, size_bytes, created_at, updated_at, deleted_at) VALUES \
                 ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            )
            .bind(&p.id)
            .bind(&p.user_id)
            .bind(&p.file_id)
            .bind(&p.storage_key)
            .bind(&p.bucket)
            .bind(p.position)
            .bind(p.width)
            .bind(p.height)
            .bind(&p.content_type)
            .bind(p.size_bytes)
            .bind(p.created_at)
            .bind(p.updated_at)
            .bind(p.deleted_at),
        )
        .await
        .map(|_| ())
    }

    async fn shift_positions(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        from: i32,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "UPDATE photos SET position = position + 1, updated_at = $1 \
                 WHERE deleted_at IS NULL AND user_id = $2::uuid AND position >= $3",
            )
            .bind(at)
            .bind(user_id)
            .bind(from),
        )
        .await
        .map(|_| ())
    }

    async fn set_position(
        &self,
        conn: Conn<'_>,
        photo_id: &str,
        position: i32,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query("UPDATE photos SET position = $1, updated_at = $2 WHERE id = $3::uuid")
                .bind(position)
                .bind(at)
                .bind(photo_id),
        )
        .await
        .map(|_| ())
    }

    async fn soft_delete_photo(
        &self,
        conn: Conn<'_>,
        photo_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Ok(exec(
            conn,
            sqlx::query(
                "UPDATE photos SET deleted_at = $1, updated_at = $1 \
                 WHERE deleted_at IS NULL AND id = $2::uuid",
            )
            .bind(at)
            .bind(photo_id),
        )
        .await?
            > 0)
    }
}
