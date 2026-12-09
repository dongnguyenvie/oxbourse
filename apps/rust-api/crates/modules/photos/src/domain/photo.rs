//! The `photos` row and its limits (PHO-1, PHO-2, PHO-10). The limits mirror `PHOTO_LIMITS` of
//! `packages/core` (ENG-596).

use std::time::Duration;

use chrono::{DateTime, Utc};

/// PHO-1: a gallery holds at most this many photos.
pub const PHOTOS_MAX: i64 = 9;
/// PHO-2: largest upload (bytes).
pub const PHOTO_MAX_BYTES: i64 = 10 * 1024 * 1024;
/// PHO-2: smallest side (pixels).
pub const PHOTO_MIN_SIDE_PX: u32 = 320;
/// Largest side accepted after processing (pixels).
pub const MAX_DIMENSION_PX: u32 = 20000;
/// The base name of the presigned file (`photo.<ext>`).
pub const PHOTO_UPLOAD_NAME: &str = "photo";
/// Quality the original is re-encoded with.
pub const ORIGINAL_QUALITY: u8 = 90;

/// How long a signed photo URL lives (PHO-10).
pub const PHOTO_URL_TTL: Duration = Duration::from_secs(15 * 60);
/// How long a signed photo URL for the console lives.
pub const ADMIN_PHOTO_URL_TTL: Duration = Duration::from_secs(10 * 60);

/// Accepted upload types and the extension of the presigned file name.
pub const PHOTO_CONTENT_TYPES: &[(&str, &str)] = &[
    ("image/jpeg", "jpg"),
    ("image/png", "png"),
    ("image/webp", "webp"),
    ("image/heic", "heic"),
];

/// The file extension of an accepted content type.
pub fn extension_of(content_type: &str) -> Option<&'static str> {
    PHOTO_CONTENT_TYPES
        .iter()
        .find(|(t, _)| *t == content_type)
        .map(|(_, e)| *e)
}

/// A row of `photos`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub id: String,
    pub user_id: String,
    pub file_id: String,
    pub storage_key: String,
    pub bucket: String,
    pub position: i32,
    pub width: i32,
    pub height: i32,
    pub content_type: String,
    pub size_bytes: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
