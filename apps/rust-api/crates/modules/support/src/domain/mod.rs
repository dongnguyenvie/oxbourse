//! Entities and rules of the support module (no IO).

pub mod jobs;

use std::time::Duration;

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{SupportCategory, SupportRequestStatus};
use oxb_kernel_core::{AppError, codes};

/// Message length bounds (APP-15, APP-18), in characters after trimming.
pub const MESSAGE_MIN: usize = 10;
pub const MESSAGE_MAX: usize = 2000;
/// Admin note bound.
pub const NOTE_MAX: usize = 2000;
/// Submissions per member (per IP when signed out) in [`SUBMIT_WINDOW`].
pub const SUBMIT_LIMIT: u32 = 5;
pub const SUBMIT_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);
/// Screenshot size cap (5 MB).
pub const SCREENSHOT_MAX_BYTES: i64 = 5 * 1024 * 1024;

/// Lifetime of the screenshot URL handed to the admin console (APP-20b).
pub const ATTACHMENT_URL_TTL: Duration = Duration::from_secs(10 * 60);

/// Audit vocabulary of this module.
pub const AUDIT_ENTITY_SUPPORT_REQUEST: &str = "SupportRequest";
pub const AUDIT_ACTION_CLOSE: &str = "support_request.close";

/// Groups of the admin queue: SAFETY first, then the rest.
pub const GROUP_SAFETY: i32 = 0;
pub const GROUP_REST: i32 = 1;

/// One support or feedback request (table `support_requests`).
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: String,
    pub user_id: Option<String>,
    pub email: Option<String>,
    pub category: SupportCategory,
    pub message: String,
    pub app_version: Option<String>,
    pub platform: Option<String>,
    pub locale: Option<String>,
    pub attachment_file_id: Option<String>,
    pub status: SupportRequestStatus,
    pub admin_note: Option<String>,
    pub closed_by_id: Option<String>,
    pub closed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// The admin queue filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListFilter {
    pub status: Option<SupportRequestStatus>,
    pub category: Option<SupportCategory>,
}

pub fn email_required() -> AppError {
    AppError::bad_request(codes::EMAIL_REQUIRED, "")
}

pub fn not_found() -> AppError {
    AppError::not_found("support request not found")
}

pub fn already_closed() -> AppError {
    AppError::bad_request(codes::ALREADY_CLOSED, "")
}

pub fn note_required() -> AppError {
    AppError::bad_request(codes::NOTE_REQUIRED, "")
}

pub fn no_recipient() -> AppError {
    AppError::bad_request(codes::NO_RECIPIENT, "")
}

pub fn invalid_attachment() -> AppError {
    AppError::bad_request(codes::INVALID_ATTACHMENT, "")
}
