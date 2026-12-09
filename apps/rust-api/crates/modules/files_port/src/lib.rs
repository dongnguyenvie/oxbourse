//! `oxb_mod_files_port`: what other modules may use of the files module: DTOs only (ENG-583). A
//! consumer (support, chats, photos, users export) never depends on `oxb_mod_files`; it declares the
//! trait it needs in its own crate, and `oxb_app` adapts `oxb_mod_files::FilesProvider` to it in
//! `adapters/<consumer>_files.rs`.

#![deny(missing_docs)]
use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

/// A file as other modules see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRef {
    /// Id.
    pub id: String,
    /// Feature type.
    pub feature_type: FileFeatureType,
    /// Status.
    pub status: FileStatus,
    /// Storage key.
    pub storage_key: String,
    /// Bucket.
    pub bucket: String,
    /// Content type.
    pub content_type: String,
    /// Size.
    pub size: i64,
}

/// What a consumer asks to presign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresignRequest {
    /// Filename.
    pub filename: String,
    /// Content type.
    pub content_type: String,
    /// File size.
    pub file_size: i64,
    /// Feature type.
    pub feature_type: FileFeatureType,
}

/// A presigned upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadRef {
    /// File.
    pub file: FileRef,
    /// Upload url.
    pub upload_url: String,
    /// Headers.
    pub headers: BTreeMap<String, String>,
    /// Expires in.
    pub expires_in: i64,
    /// Expires at.
    pub expires_at: DateTime<Utc>,
}
