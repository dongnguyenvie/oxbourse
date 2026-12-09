//! The objects the operations answer and accept.

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{DevicePlatform, Locale, SupportCategory, SupportRequestStatus};
use oxb_kernel_core::{AppError, FieldError};
use oxb_mod_files_port::{FileRef, UploadRef};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::app::Row;

/// A 422 for one refused field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

// `SupportCategory` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum CategoryChoice {
    #[serde(rename = "ACCOUNT")]
    Account,
    #[serde(rename = "BILLING")]
    Billing,
    #[serde(rename = "SAFETY")]
    Safety,
    #[serde(rename = "BUG")]
    Bug,
    #[serde(rename = "FEEDBACK")]
    Feedback,
    #[serde(rename = "OTHER")]
    Other,
}

impl From<CategoryChoice> for SupportCategory {
    fn from(c: CategoryChoice) -> Self {
        match c {
            CategoryChoice::Account => Self::Account,
            CategoryChoice::Billing => Self::Billing,
            CategoryChoice::Safety => Self::Safety,
            CategoryChoice::Bug => Self::Bug,
            CategoryChoice::Feedback => Self::Feedback,
            CategoryChoice::Other => Self::Other,
        }
    }
}

impl From<SupportCategory> for CategoryChoice {
    fn from(c: SupportCategory) -> Self {
        match c {
            SupportCategory::Account => Self::Account,
            SupportCategory::Billing => Self::Billing,
            SupportCategory::Safety => Self::Safety,
            SupportCategory::Bug => Self::Bug,
            SupportCategory::Feedback => Self::Feedback,
            SupportCategory::Other => Self::Other,
        }
    }
}

// `SupportRequestStatus` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum SupportStatusChoice {
    #[serde(rename = "OPEN")]
    Open,
    #[serde(rename = "CLOSED")]
    Closed,
}

impl From<SupportStatusChoice> for SupportRequestStatus {
    fn from(s: SupportStatusChoice) -> Self {
        match s {
            SupportStatusChoice::Open => Self::Open,
            SupportStatusChoice::Closed => Self::Closed,
        }
    }
}

impl From<SupportRequestStatus> for SupportStatusChoice {
    fn from(s: SupportRequestStatus) -> Self {
        match s {
            SupportRequestStatus::Open => Self::Open,
            SupportRequestStatus::Closed => Self::Closed,
        }
    }
}

// `DevicePlatform` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum PlatformChoice {
    #[serde(rename = "IOS")]
    Ios,
    #[serde(rename = "ANDROID")]
    Android,
    #[serde(rename = "WEB")]
    Web,
}

impl From<PlatformChoice> for DevicePlatform {
    fn from(p: PlatformChoice) -> Self {
        match p {
            PlatformChoice::Ios => Self::Ios,
            PlatformChoice::Android => Self::Android,
            PlatformChoice::Web => Self::Web,
        }
    }
}

// `Locale` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum SupportLocaleChoice {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "vi")]
    Vi,
}

impl From<SupportLocaleChoice> for Locale {
    fn from(l: SupportLocaleChoice) -> Self {
        match l {
            SupportLocaleChoice::En => Self::En,
            SupportLocaleChoice::Vi => Self::Vi,
        }
    }
}

// A support or feedback request.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupportRequest {
    id: String,
    #[schema(required = true)]
    user_id: Option<String>,
    #[schema(required = true)]
    email: Option<String>,
    /// Admin only: the signed-in requester's account email
    #[schema(required = true)]
    account_email: Option<String>,
    /// Admin only
    #[schema(required = true)]
    member_first_name: Option<String>,
    #[schema(inline)]
    category: CategoryChoice,
    message: String,
    #[schema(required = true)]
    app_version: Option<String>,
    #[schema(required = true)]
    platform: Option<String>,
    #[schema(required = true)]
    locale: Option<String>,
    #[schema(inline)]
    status: SupportStatusChoice,
    #[schema(required = true)]
    admin_note: Option<String>,
    /// Signed read URL of the screenshot (10 minutes)
    #[schema(required = true)]
    attachment_url: Option<String>,
    #[schema(required = true)]
    closed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<Row> for SupportRequest {
    fn from(row: Row) -> Self {
        let r = row.request;
        let (account_email, member_first_name) = match row.member {
            Some(m) => (m.email, m.first_name),
            None => (None, None),
        };
        Self {
            id: r.id,
            user_id: r.user_id,
            email: r.email,
            account_email,
            member_first_name,
            category: r.category.into(),
            message: r.message,
            app_version: r.app_version,
            platform: r.platform,
            locale: r.locale,
            status: r.status.into(),
            admin_note: r.admin_note,
            attachment_url: row.attachment_url,
            closed_at: r.closed_at,
            created_at: r.created_at,
        }
    }
}

// A screenshot upload file.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupportFile {
    id: String,
    feature_type: String,
    status: String,
}

impl From<FileRef> for SupportFile {
    fn from(f: FileRef) -> Self {
        Self {
            id: f.id,
            feature_type: f.feature_type.as_str().to_owned(),
            status: f.status.as_str().to_owned(),
        }
    }
}

// A presigned screenshot upload.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UploadStruct {
    file: SupportFile,
    upload_url: String,
    #[schema(format = Int64)]
    expires_in: i64,
    expires_at: DateTime<Utc>,
}

impl From<UploadRef> for UploadStruct {
    fn from(u: UploadRef) -> Self {
        Self {
            file: u.file.into(),
            upload_url: u.upload_url,
            expires_in: u.expires_in,
            expires_at: u.expires_at,
        }
    }
}
