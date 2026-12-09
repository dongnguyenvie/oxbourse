//! The use cases of the files module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx.

mod cleanup_orphans_job;
mod confirm_file_upload;
mod create_presigned_upload;
mod provider;
#[cfg(test)]
#[path = "../../tests/harness/mod.rs"]
pub(crate) mod testing;

pub use confirm_file_upload::ConfirmFileUpload;
pub use create_presigned_upload::{PresignInput, Presigned};
pub use provider::FilesProvider;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_ratelimit::Limiter;
use oxb_infra_storage::ObjectStore;
use oxb_kernel_core::enums::FileStatus;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError};
use oxb_kernel_http::{GuardState, Guards};

use crate::domain::File;
use crate::domain::errors::file_not_found;

/// The `files` table. `conn` is the pool or the open transaction.
#[async_trait]
pub trait Repository: Send + Sync {
    async fn create(&self, conn: Conn<'_>, f: &File) -> Result<(), DbError>;
    async fn find_owned(
        &self,
        conn: Conn<'_>,
        id: &str,
        user_id: &str,
    ) -> Result<Option<File>, DbError>;
    async fn find_by_id(&self, conn: Conn<'_>, id: &str) -> Result<Option<File>, DbError>;
    /// `PENDING` to `UPLOADED` for the owner; whether this call won.
    async fn mark_uploaded(
        &self,
        conn: Conn<'_>,
        id: &str,
        user_id: &str,
        etag: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    /// `UPLOADED` to `ATTACHED` for the owner; whether this call won.
    async fn claim(
        &self,
        conn: Conn<'_>,
        id: &str,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    /// `ATTACHED` to `DELETED`.
    async fn retire(&self, conn: Conn<'_>, id: &str, now: DateTime<Utc>) -> Result<(), DbError>;
    /// A deletable status to `DELETED`; whether this call won.
    async fn retire_deletable(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    async fn delete_retired(&self, conn: Conn<'_>, id: &str) -> Result<(), DbError>;
    async fn list_orphans(
        &self,
        conn: Conn<'_>,
        cutoff: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<File>, DbError>;
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub storage: Arc<dyn ObjectStore>,
    pub guards: Arc<Guards>,
    /// `S3_PUBLIC_URL` (empty when unset).
    pub public_url: String,
    /// `S3_KEY_PREFIX`.
    pub key_prefix: String,
    /// `S3_PRESIGN_TTL_S`.
    pub presign_ttl: Duration,
    /// Counts presigned uploads per member (ENG-603).
    pub limiter: Arc<dyn Limiter>,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
    clock: Arc<dyn Clock>,
    storage: Arc<dyn ObjectStore>,
    guards: Arc<Guards>,
    public_url: String,
    key_prefix: String,
    presign_ttl: Duration,
    limiter: Arc<dyn Limiter>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            repo: c.repo,
            db: c.db,
            clock: c.clock,
            storage: c.storage,
            guards: c.guards,
            public_url: c.public_url,
            key_prefix: c.key_prefix,
            presign_ttl: c.presign_ttl,
            limiter: c.limiter,
        }
    }

    /// The public URL of a public file, empty otherwise.
    pub fn public_url_of(&self, f: &File) -> String {
        let base = self.public_url.trim_end_matches('/');
        if !f.is_public || base.is_empty() {
            return String::new();
        }
        let prefix = self.key_prefix.trim_matches('/');
        if prefix.is_empty() {
            format!("{base}/{}", f.storage_key)
        } else {
            format!("{base}/{prefix}/{}", f.storage_key)
        }
    }

    /// The file when `user_id` owns it, else 404.
    pub async fn owned(&self, id: &str, user_id: &str) -> Result<File, AppError> {
        if !oxb_kernel_core::ids::valid(id) || !oxb_kernel_core::ids::valid(user_id) {
            return Err(file_not_found());
        }
        self.repo
            .find_owned(self.db.conn(), id, user_id)
            .await?
            .ok_or_else(file_not_found)
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}

/// Whether a status counts as confirmed.
pub fn is_confirmed(s: FileStatus) -> bool {
    matches!(s, FileStatus::Uploaded | FileStatus::Attached)
}
