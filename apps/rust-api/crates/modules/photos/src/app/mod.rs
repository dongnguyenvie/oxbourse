//! The use cases of the photos module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx.

mod compact_positions;
mod confirm_photo_upload;
mod create_photo_upload;
mod delete_photo;
mod member_photos;
mod my_photos;
mod provider;
mod reorder_photos;
#[cfg(test)]
pub(crate) mod testing;

pub use confirm_photo_upload::{ConfirmPhotoUpload, ConfirmPhotoUploadInput};
pub use create_photo_upload::{CreatePhotoUpload, CreatePhotoUploadInput};
pub use delete_photo::DeletePhoto;
pub use member_photos::MemberPhotos;
pub use my_photos::MyPhotos;
pub use provider::PhotosProvider;
pub use reorder_photos::{ReorderPhotos, ReorderPhotosInput};

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_imageproc::Processor;
use oxb_infra_storage::ObjectStore;
use oxb_kernel_core::enums::FileFeatureType;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError};
use oxb_kernel_http::{GuardState, Guards};

use crate::domain::Photo;

/// The `photos` table. `conn` is the pool or the open transaction.
#[async_trait]
pub trait Repository: Send + Sync {
    /// Takes the transaction-scoped advisory lock of `key`: two writes on one member's set never
    /// interleave.
    async fn lock(&self, conn: Conn<'_>, key: &str) -> Result<(), DbError>;
    /// The member's live photos by position.
    async fn active_photos(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<Photo>, DbError>;
    /// Every photo of the member, live first.
    async fn all_photos(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<Photo>, DbError>;
    async fn count_active(&self, conn: Conn<'_>, user_id: &str) -> Result<i64, DbError>;
    async fn photo_by_file(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        file_id: &str,
    ) -> Result<Option<Photo>, DbError>;
    async fn live_photo(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        photo_id: &str,
    ) -> Result<Option<Photo>, DbError>;
    /// The live photo at position 0 of each member among `user_ids`.
    async fn first_photos(
        &self,
        conn: Conn<'_>,
        user_ids: &[String],
    ) -> Result<Vec<Photo>, DbError>;
    async fn create_photo(&self, conn: Conn<'_>, p: &Photo) -> Result<(), DbError>;
    /// Moves the live photos at `from` or later one slot down.
    async fn shift_positions(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        from: i32,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;
    async fn set_position(
        &self,
        conn: Conn<'_>,
        photo_id: &str,
        position: i32,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;
    async fn soft_delete_photo(
        &self,
        conn: Conn<'_>,
        photo_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError>;
}

/// What a consumer asks the files module to presign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadRequest {
    pub filename: String,
    pub content_type: String,
    pub size: i64,
    pub feature_type: FileFeatureType,
}

/// A presigned upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadSlot {
    pub file_id: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub expires_at: DateTime<Utc>,
}

/// A confirmed upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadedFile {
    pub id: String,
    pub key: String,
    pub bucket: String,
    pub feature_type: FileFeatureType,
}

/// The files module as photos consumes it; `oxb_app` adapts it in `adapters/photos_files.rs`
/// (ENG-583).
#[async_trait]
pub trait Files: Send + Sync {
    async fn presign(&self, user_id: &str, r: UploadRequest) -> Result<UploadSlot, AppError>;
    async fn confirm(&self, file_id: &str, user_id: &str) -> Result<UploadedFile, AppError>;
    /// Claims an uploaded file for its owner; whether it won.
    async fn attach(&self, file_id: &str, user_id: &str) -> Result<bool, AppError>;
    async fn release(&self, file_id: &str) -> Result<(), AppError>;
}

/// A member whose gallery others may read.
#[async_trait]
pub trait Members: Send + Sync {
    /// The member exists and is not suspended, banned or deleted.
    async fn visible(&self, user_id: &str) -> Result<bool, AppError>;
}

/// Block lookups (safety module).
#[async_trait]
pub trait Blocks: Send + Sync {
    /// Whether `a` and `b` are in a block either way.
    async fn is_blocked(&self, a: &str, b: &str) -> Result<bool, AppError>;
}

/// The providers photos consumes, bound at boot by `oxb_app::modules::photos`.
#[derive(Clone)]
pub struct Consumers {
    pub files: Arc<dyn Files>,
    pub members: Arc<dyn Members>,
    pub blocks: Arc<dyn Blocks>,
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub storage: Arc<dyn ObjectStore>,
    pub images: Arc<dyn Processor>,
    pub guards: Arc<Guards>,
    pub consumers: Consumers,
    /// `PHOTO_CDN_URL`: when set, photo URLs are `<url>/<key>` instead of signed (PHO-10).
    pub cdn_url: Option<String>,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
    clock: Arc<dyn Clock>,
    storage: Arc<dyn ObjectStore>,
    images: Arc<dyn Processor>,
    guards: Arc<Guards>,
    consumers: Consumers,
    cdn_url: String,
}

/// A photo with its URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoView {
    pub id: String,
    pub url: String,
    pub position: i32,
    pub width: i32,
    pub height: i32,
    pub created_at: DateTime<Utc>,
}

/// The advisory lock key of one member's gallery.
fn photo_lock(user_id: &str) -> String {
    format!("photos:{user_id}")
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            repo: c.repo,
            db: c.db,
            clock: c.clock,
            storage: c.storage,
            images: c.images,
            guards: c.guards,
            consumers: c.consumers,
            cdn_url: c.cdn_url.unwrap_or_default(),
        }
    }

    /// The URL of `key`: the CDN one when configured, else a signed GET.
    pub(crate) async fn url_of(&self, key: &str, ttl: Duration) -> Result<String, AppError> {
        if !self.cdn_url.is_empty() {
            let path: Vec<String> = key.split('/').map(escape_segment).collect();
            return Ok(format!(
                "{}/{}",
                self.cdn_url.trim_end_matches('/'),
                path.join("/")
            ));
        }
        self.storage
            .presign_get(key, ttl)
            .await
            .map_err(AppError::internal)
    }

    /// A photo row with its URL.
    pub(crate) async fn view(&self, p: &Photo) -> Result<PhotoView, AppError> {
        Ok(PhotoView {
            url: self
                .url_of(&p.storage_key, crate::domain::PHOTO_URL_TTL)
                .await?,
            id: p.id.clone(),
            position: p.position,
            width: p.width,
            height: p.height,
            created_at: p.created_at,
        })
    }

    pub(crate) async fn views(&self, rows: &[Photo]) -> Result<Vec<PhotoView>, AppError> {
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(self.view(r).await?);
        }
        Ok(out)
    }
}

/// Percent-escapes one path segment.
fn escape_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'$'
            | b'&'
            | b'+'
            | b'='
            | b':'
            | b'@' => out.push(char::from(b)),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
