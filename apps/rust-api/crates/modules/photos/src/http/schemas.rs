//! The objects several operations answer.

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::PhotoView;

// A photo of a gallery.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Photo {
    #[schema(format = Uuid)]
    id: String,
    /// Short-lived signed GET URL (15 minutes by default), or the CDN URL
    url: String,
    /// 0-based slot; 0 is shown first
    #[schema(format = Int64)]
    position: i64,
    #[schema(format = Int64)]
    width: i64,
    #[schema(format = Int64)]
    height: i64,
    created_at: DateTime<Utc>,
}

impl From<PhotoView> for Photo {
    fn from(p: PhotoView) -> Self {
        Self {
            id: p.id,
            url: p.url,
            position: i64::from(p.position),
            width: i64::from(p.width),
            height: i64::from(p.height),
            created_at: p.created_at,
        }
    }
}

// A gallery in order.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PhotosOutput {
    #[schema(nullable = true)]
    data: Vec<Photo>,
}

impl PhotosOutput {
    pub fn of(rows: Vec<PhotoView>) -> Self {
        Self {
            data: rows.into_iter().map(Photo::from).collect(),
        }
    }
}

/// A 422 on one field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// Refuses a malformed `format: uuid` value.
pub fn check_uuid(location: &str, value: &str) -> Result<(), AppError> {
    if oxb_kernel_core::ids::valid(value) {
        Ok(())
    } else {
        Err(invalid(location, "expected string to be RFC 9562 UUID"))
    }
}
