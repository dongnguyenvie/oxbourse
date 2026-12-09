//! The `File` object both operations answer.

use oxb_kernel_core::enums::{FileFeatureType, FileStatus};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::app::UseCases;
use crate::domain::File as FileRow;

// `FileFeatureType` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum FeatureChoice {
    #[serde(rename = "PROFILE_PHOTO")]
    ProfilePhoto,
    #[serde(rename = "CHAT_PHOTO")]
    ChatPhoto,
    #[serde(rename = "SUPPORT_SCREENSHOT")]
    SupportScreenshot,
}

impl From<FeatureChoice> for FileFeatureType {
    fn from(f: FeatureChoice) -> Self {
        match f {
            FeatureChoice::ProfilePhoto => Self::ProfilePhoto,
            FeatureChoice::ChatPhoto => Self::ChatPhoto,
            FeatureChoice::SupportScreenshot => Self::SupportScreenshot,
        }
    }
}

impl From<FileFeatureType> for FeatureChoice {
    fn from(f: FileFeatureType) -> Self {
        match f {
            FileFeatureType::ProfilePhoto => Self::ProfilePhoto,
            FileFeatureType::ChatPhoto => Self::ChatPhoto,
            FileFeatureType::SupportScreenshot => Self::SupportScreenshot,
        }
    }
}

// `FileStatus` on the wire.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum StatusChoice {
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "UPLOADED")]
    Uploaded,
    #[serde(rename = "ATTACHED")]
    Attached,
    #[serde(rename = "DELETED")]
    Deleted,
}

impl From<FileStatus> for StatusChoice {
    fn from(s: FileStatus) -> Self {
        match s {
            FileStatus::Pending => Self::Pending,
            FileStatus::Uploaded => Self::Uploaded,
            FileStatus::Attached => Self::Attached,
            FileStatus::Deleted => Self::Deleted,
        }
    }
}

// A stored file.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct File {
    id: String,
    key: String,
    bucket: String,
    original_name: String,
    content_type: String,
    #[schema(format = Int64)]
    size: i64,
    #[schema(inline)]
    feature_type: FeatureChoice,
    is_public: bool,
    #[schema(inline)]
    status: StatusChoice,
    /// Public URL; only for public files
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    url: Option<String>,
    #[schema(required = true)]
    etag: Option<String>,
}

/// Builds the response object; `url` only for a public file with a configured public base.
pub fn file_of(cases: &UseCases, f: FileRow) -> File {
    let url = cases.public_url_of(&f);
    File {
        url: (!url.is_empty()).then_some(url),
        id: f.id,
        key: f.storage_key,
        bucket: f.bucket,
        original_name: f.original_name,
        content_type: f.content_type,
        size: f.size,
        feature_type: f.feature_type.into(),
        is_public: f.is_public,
        status: f.status.into(),
        etag: f.etag,
    }
}
