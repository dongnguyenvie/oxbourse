//! The `files` repository (ENG-593).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{FileFeatureType, FileStatus};
use oxb_kernel_db::{Conn, DbError, first};

use crate::app::Repository;
use crate::domain::File;
use crate::domain::file::DELETABLE_STATUSES;

/// Postgres implementation of [`Repository`]. Stateless.
pub struct PgFiles;

/// Every column the module reads; ids are cast to text.
const COLUMNS: &str = "id::text AS id, owner_user_id::text AS owner_user_id, storage_key, bucket, \
    original_name, content_type, size, folder, feature_type, is_public, status, etag, \
    created_at, updated_at";

#[derive(sqlx::FromRow)]
struct FileRow {
    id: String,
    owner_user_id: String,
    storage_key: String,
    bucket: String,
    original_name: String,
    content_type: String,
    size: i32,
    folder: Option<String>,
    feature_type: String,
    is_public: bool,
    status: String,
    etag: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

fn decode_err(msg: String) -> DbError {
    DbError::Other(sqlx::Error::Decode(msg.into()))
}

fn feature_of(s: &str) -> Result<FileFeatureType, DbError> {
    FileFeatureType::ALL
        .iter()
        .copied()
        .find(|f| f.as_str() == s)
        .ok_or_else(|| decode_err(format!("files: unknown feature_type {s}")))
}

fn status_of(s: &str) -> Result<FileStatus, DbError> {
    FileStatus::ALL
        .iter()
        .copied()
        .find(|f| f.as_str() == s)
        .ok_or_else(|| decode_err(format!("files: unknown status {s}")))
}

impl TryFrom<FileRow> for File {
    type Error = DbError;

    fn try_from(r: FileRow) -> Result<Self, DbError> {
        Ok(Self {
            feature_type: feature_of(&r.feature_type)?,
            status: status_of(&r.status)?,
            id: r.id,
            owner_user_id: r.owner_user_id,
            storage_key: r.storage_key,
            bucket: r.bucket,
            original_name: r.original_name,
            content_type: r.content_type,
            size: i64::from(r.size),
            folder: r.folder,
            is_public: r.is_public,
            etag: r.etag,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
    }
}

fn deletable() -> Vec<&'static str> {
    DELETABLE_STATUSES.iter().map(|s| s.as_str()).collect()
}

async fn exec(
    conn: Conn<'_>,
    q: sqlx::query::Query<'_, sqlx::Postgres, sqlx::postgres::PgArguments>,
) -> Result<u64, DbError> {
    let mut guard = conn.acquire().await?;
    let r = q.execute(&mut *guard).await.map_err(DbError::from_sqlx)?;
    Ok(r.rows_affected())
}

#[async_trait]
impl Repository for PgFiles {
    async fn create(&self, conn: Conn<'_>, f: &File) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "INSERT INTO files (id, owner_user_id, storage_key, bucket, original_name, \
                 content_type, size, folder, feature_type, is_public, status, etag, created_at, \
                 updated_at) VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9, $10, $11, \
                 $12, $13, $14)",
            )
            .bind(&f.id)
            .bind(&f.owner_user_id)
            .bind(&f.storage_key)
            .bind(&f.bucket)
            .bind(&f.original_name)
            .bind(&f.content_type)
            .bind(f.size as i32)
            .bind(&f.folder)
            .bind(f.feature_type.as_str())
            .bind(f.is_public)
            .bind(f.status.as_str())
            .bind(&f.etag)
            .bind(f.created_at)
            .bind(f.updated_at),
        )
        .await
        .map(|_| ())
    }

    async fn find_owned(
        &self,
        conn: Conn<'_>,
        id: &str,
        user_id: &str,
    ) -> Result<Option<File>, DbError> {
        let row: Option<FileRow> = first(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM files WHERE id = $1::uuid AND owner_user_id = $2::uuid \
                 LIMIT 1"
            ))
            .bind(id)
            .bind(user_id),
        )
        .await?;
        row.map(File::try_from).transpose()
    }

    async fn find_by_id(&self, conn: Conn<'_>, id: &str) -> Result<Option<File>, DbError> {
        let row: Option<FileRow> = first(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM files WHERE id = $1::uuid LIMIT 1"
            ))
            .bind(id),
        )
        .await?;
        row.map(File::try_from).transpose()
    }

    async fn mark_uploaded(
        &self,
        conn: Conn<'_>,
        id: &str,
        user_id: &str,
        etag: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Ok(exec(
            conn,
            sqlx::query(
                "UPDATE files SET status = $1, etag = $2, updated_at = $3 \
                 WHERE id = $4::uuid AND owner_user_id = $5::uuid AND status = $6",
            )
            .bind(FileStatus::Uploaded.as_str())
            .bind(etag)
            .bind(now)
            .bind(id)
            .bind(user_id)
            .bind(FileStatus::Pending.as_str()),
        )
        .await?
            > 0)
    }

    async fn claim(
        &self,
        conn: Conn<'_>,
        id: &str,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Ok(exec(
            conn,
            sqlx::query(
                "UPDATE files SET status = $1, updated_at = $2 \
                 WHERE id = $3::uuid AND owner_user_id = $4::uuid AND status = $5",
            )
            .bind(FileStatus::Attached.as_str())
            .bind(now)
            .bind(id)
            .bind(user_id)
            .bind(FileStatus::Uploaded.as_str()),
        )
        .await?
            > 0)
    }

    async fn retire(&self, conn: Conn<'_>, id: &str, now: DateTime<Utc>) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "UPDATE files SET status = $1, updated_at = $2 WHERE id = $3::uuid AND status = $4",
            )
            .bind(FileStatus::Deleted.as_str())
            .bind(now)
            .bind(id)
            .bind(FileStatus::Attached.as_str()),
        )
        .await
        .map(|_| ())
    }

    async fn retire_deletable(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Ok(exec(
            conn,
            sqlx::query(
                "UPDATE files SET status = $1, updated_at = $2 \
                 WHERE id = $3::uuid AND status = ANY($4)",
            )
            .bind(FileStatus::Deleted.as_str())
            .bind(now)
            .bind(id)
            .bind(deletable()),
        )
        .await?
            > 0)
    }

    async fn delete_retired(&self, conn: Conn<'_>, id: &str) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query("DELETE FROM files WHERE id = $1::uuid AND status = $2")
                .bind(id)
                .bind(FileStatus::Deleted.as_str()),
        )
        .await
        .map(|_| ())
    }

    async fn list_orphans(
        &self,
        conn: Conn<'_>,
        cutoff: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<File>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<FileRow> = sqlx::query_as(&format!(
            "SELECT {COLUMNS} FROM files WHERE status = ANY($1) AND created_at < $2 \
             ORDER BY created_at ASC LIMIT $3"
        ))
        .bind(deletable())
        .bind(cutoff)
        .bind(limit)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter().map(File::try_from).collect()
    }
}
