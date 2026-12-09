//! The data export (ACC-140..145): the files each module adds to the member's archive, the
//! `data_exports` repository and the refusals of the three operations.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::{Conn, DbError};
use serde_json::Value;

/// A row of `data_exports`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataExport {
    pub id: String,
    pub user_id: String,
    pub status: String,
    pub requested_at: DateTime<Utc>,
    pub ready_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub storage_key: Option<String>,
}

/// One file of the ZIP: JSON (written indented) or a raw body.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportFile {
    pub name: String,
    pub content: ExportContent,
}

/// What an [`ExportFile`] holds.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportContent {
    Json(Value),
    Body(Vec<u8>),
}

impl ExportFile {
    pub fn json(name: impl Into<String>, value: Value) -> Self {
        Self {
            name: name.into(),
            content: ExportContent::Json(value),
        }
    }

    pub fn body(name: impl Into<String>, body: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            content: ExportContent::Body(body),
        }
    }
}

/// One row of a module's export file. `row` is serialised as the owning module exports it; `key`
/// is the row's own id and `ref_id` the member the row names (a block's or report's member) or,
/// for a message, the conversation it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportRecord {
    pub row: Value,
    pub key: String,
    pub ref_id: String,
}

/// The photos part of the export: `photos.json` and the original files.
#[derive(Debug, Clone, PartialEq)]
pub struct PhotosExport {
    pub photos: Value,
    pub bodies: Vec<ExportFile>,
}

/// What the member blocked and reported.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SafetyExport {
    pub blocks: Vec<ExportRecord>,
    pub reports: Vec<ExportRecord>,
}

/// The files each module owns (`photos/`, `messages.json`, ..., ACC-141). Other members appear by
/// first name only: the rule is the users module's, the data is the module's. `oxb_app` adapts the
/// providers to it in `adapters/users_exports.rs`.
#[async_trait]
pub trait Exports: Send + Sync {
    async fn photos(&self, user_id: &str) -> Result<PhotosExport, AppError>;

    /// The messages the member sent; `ref_id` is the conversation id.
    async fn messages(&self, user_id: &str) -> Result<Vec<ExportRecord>, AppError>;

    async fn safety(&self, user_id: &str) -> Result<SafetyExport, AppError>;

    async fn subscriptions(&self, user_id: &str) -> Result<Value, AppError>;
}

/// A sign-in method of the member (`account.json` `signInMethods`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportIdentity {
    pub provider: String,
    pub email: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// A document the member accepted (`consents.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportConsent {
    pub document: String,
    pub version: String,
    pub accepted_at: DateTime<Utc>,
    pub platform: Option<String>,
    pub app_version: Option<String>,
}

/// The `data_exports` table, plus the member's identities and consents the archive lists.
#[async_trait]
pub trait DataExportRepository: Send + Sync {
    /// The newest request (ACC-145).
    async fn latest_export(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Option<DataExport>, DbError>;

    /// The newest request that did not fail (the ACC-140 cooldown).
    async fn latest_counted_export(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Option<DataExport>, DbError>;

    async fn create_export(
        &self,
        conn: Conn<'_>,
        id: &str,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// The row, or `None` (a malformed id is no row).
    async fn find_export(&self, conn: Conn<'_>, id: &str) -> Result<Option<DataExport>, DbError>;

    #[allow(clippy::too_many_arguments)]
    async fn mark_export_ready(
        &self,
        conn: Conn<'_>,
        id: &str,
        ready_at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
        key: &str,
        bucket: &str,
        size: i32,
    ) -> Result<(), DbError>;

    /// FAILED, only while PENDING.
    async fn mark_export_failed(&self, conn: Conn<'_>, id: &str) -> Result<(), DbError>;

    /// READY exports whose `expires_at` is not after `now`.
    async fn due_exports(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<DataExport>, DbError>;

    /// EXPIRED, with the storage key and bucket cleared.
    async fn mark_export_expired(&self, conn: Conn<'_>, id: &str) -> Result<(), DbError>;

    async fn identities_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Vec<ExportIdentity>, DbError>;

    async fn consents_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Vec<ExportConsent>, DbError>;
}

/// 400 `EXPORT_RATE_LIMITED` with `retryAt` (RFC 3339, UTC).
pub(super) fn export_rate_limited(retry_at: DateTime<Utc>) -> AppError {
    AppError::bad_request(codes::EXPORT_RATE_LIMITED, "one export per 24 hours").with_extra(
        "retryAt",
        retry_at.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true),
    )
}

/// 400 `EXPORT_NOT_READY`.
pub(super) fn export_not_ready() -> AppError {
    AppError::bad_request(codes::EXPORT_NOT_READY, "export not ready")
}

/// 400 `EXPORT_EXPIRED`.
pub(super) fn export_expired() -> AppError {
    AppError::bad_request(codes::EXPORT_EXPIRED, "export expired")
}
