//! `oxb_mod_files_port`: what other modules may use of the files module: DTOs only (ENG-583). A
//! consumer (support, chats, photos, users export) never depends on `oxb_mod_files`; it declares the
//! trait it needs in its own crate, and `oxb_app` adapts `oxb_mod_files::FilesProvider` to it in
//! `adapters/<consumer>_files.rs`.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

/// A file as other modules see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRef {
    pub id: String,
    pub feature_type: FileFeatureType,
    pub status: FileStatus,
    pub storage_key: String,
    pub bucket: String,
    pub content_type: String,
    pub size: i64,
}

/// What a consumer asks to presign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresignRequest {
    pub filename: String,
    pub content_type: String,
    pub file_size: i64,
    pub feature_type: FileFeatureType,
}

/// A presigned upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadRef {
    pub file: FileRef,
    pub upload_url: String,
    pub headers: BTreeMap<String, String>,
    pub expires_in: i64,
    pub expires_at: DateTime<Utc>,
}
