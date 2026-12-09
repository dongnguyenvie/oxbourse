//! The `files` row and its limits (ENG-342).

use chrono::{DateTime, Duration, Utc};
use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

/// Cap of a gallery or chat photo.
pub const PHOTO_MAX_BYTES: i64 = 10 * 1024 * 1024;
/// Cap of a support screenshot.
pub const SUPPORT_SCREENSHOT_MAX_BYTES: i64 = 5 * 1024 * 1024;
/// Cap of any request (the contract's `fileSize` maximum).
pub const UPLOAD_MAX_BYTES: i64 = 20 * 1024 * 1024;

/// A file stays this long in `PENDING` / `UPLOADED` / `DELETED` before the cleanup retires it.
pub const ORPHAN_AGE: Duration = Duration::hours(24);

/// Presigned uploads one member may start per hour, every feature together (ENG-603): each one
/// writes a `PENDING` row.
pub const UPLOADS_PER_HOUR: u32 = 30;

/// The presign lifetime when neither the request nor `S3_PRESIGN_TTL_S` gives one.
pub const DEFAULT_TTL_SECS: i64 = 15 * 60;

/// Content types of a photo.
pub const PHOTO_TYPES: &[&str] = &["image/jpeg", "image/png", "image/webp", "image/heic"];

/// Content types any feature accepts: photos, PDF and DOCX.
pub const ATTACHMENT_TYPES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/heic",
    "application/pdf",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
];

/// Statuses the cleanup may retire.
pub const DELETABLE_STATUSES: &[FileStatus] = &[
    FileStatus::Pending,
    FileStatus::Uploaded,
    FileStatus::Deleted,
];

/// Whether the content type is accepted at all (the feature is not read).
pub fn is_accepted_type(content_type: &str) -> bool {
    ATTACHMENT_TYPES.contains(&content_type)
}

/// Only a profile photo can be public.
pub fn can_be_public(feature: FileFeatureType) -> bool {
    feature == FileFeatureType::ProfilePhoto
}

/// Every feature today is a photo feature.
pub fn is_photo_feature(_feature: FileFeatureType) -> bool {
    true
}

/// The byte cap of a photo feature.
pub fn max_bytes(feature: FileFeatureType) -> i64 {
    if feature == FileFeatureType::SupportScreenshot {
        SUPPORT_SCREENSHOT_MAX_BYTES
    } else {
        PHOTO_MAX_BYTES
    }
}

/// A row of `files`.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub id: String,
    pub owner_user_id: String,
    pub storage_key: String,
    pub bucket: String,
    pub original_name: String,
    pub content_type: String,
    pub size: i64,
    pub folder: Option<String>,
    pub feature_type: FileFeatureType,
    pub is_public: bool,
    pub status: FileStatus,
    pub etag: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// The extension of the last path element, with its dot.
pub fn path_ext(name: &str) -> &str {
    let base = name.rsplit('/').next().unwrap_or(name);
    match base.rfind('.') {
        Some(i) => &base[i..],
        None => "",
    }
}

/// The folder part of a storage key.
pub fn key_folder(user_id: &str, feature: FileFeatureType, folder: &str) -> String {
    let mut p = format!("files/{user_id}/{}", feature.as_str().to_lowercase());
    if !folder.is_empty() {
        p.push('/');
        p.push_str(folder);
    }
    p
}

/// Keeps `[a-zA-Z0-9._-]` of the extension.
pub fn safe_ext(filename: &str) -> String {
    path_ext(filename)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ext_and_key() {
        assert_eq!(safe_ext("My Photo!.JPG"), ".JPG");
        assert_eq!(safe_ext("noext"), "");
        assert_eq!(safe_ext("a.b/c"), "");
        assert_eq!(
            key_folder("u1", FileFeatureType::ProfilePhoto, ""),
            "files/u1/profile_photo"
        );
        assert_eq!(
            key_folder("u1", FileFeatureType::ChatPhoto, "x/y"),
            "files/u1/chat_photo/x/y"
        );
    }
}
