//! Refusals of the files module over the shared codes.

use std::time::Duration;

use oxb_kernel_core::{AppError, codes};

/// 400 `FILE_INVALID`.
pub fn file_invalid() -> AppError {
    AppError::bad_request(codes::FILE_INVALID, "invalid file")
}

/// 400 `FILE_MISMATCH`.
pub fn file_mismatch() -> AppError {
    AppError::bad_request(codes::FILE_MISMATCH, "file mismatch")
}

/// 409 `FILE_UNAVAILABLE`.
pub fn file_unavailable() -> AppError {
    AppError::conflict(codes::FILE_UNAVAILABLE, "file unavailable")
}

/// 404 `NOT_FOUND`: "file not found".
pub fn file_not_found() -> AppError {
    AppError::not_found("file not found")
}

/// 429 `RATE_LIMITED` with the seconds until the window resets (`retryAfterSeconds`, at least 1).
pub fn rate_limited(retry_after: Duration) -> AppError {
    AppError::rate_limited_for(retry_after)
}
