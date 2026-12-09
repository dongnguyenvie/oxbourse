//! Refusals of the chats module over the shared codes.

use std::time::Duration;

use oxb_kernel_core::{AppError, codes};

/// 404 `NOT_FOUND`: outside an open conversation of the caller, whatever the cause (CHA-29).
pub fn not_found() -> AppError {
    AppError::not_found("conversation not found")
}

/// 400 `MESSAGE_EMPTY`.
pub fn message_empty() -> AppError {
    AppError::bad_request(codes::MESSAGE_EMPTY, "")
}

/// 400 `MESSAGE_TOO_LONG`.
pub fn message_too_long() -> AppError {
    AppError::bad_request(codes::MESSAGE_TOO_LONG, "")
}

/// 400 `PHOTO_UNSUPPORTED`.
pub fn photo_unsupported() -> AppError {
    AppError::bad_request(codes::PHOTO_UNSUPPORTED, "")
}

/// 400 `UNSEND_EXPIRED`.
pub fn unsend_expired() -> AppError {
    AppError::bad_request(codes::UNSEND_EXPIRED, "")
}

/// 400 `INVALID_TARGET` (CHA-124): a conversation with oneself.
pub fn invalid_target() -> AppError {
    AppError::bad_request(codes::INVALID_TARGET, "")
}

/// 403 `CHAT_NOT_ALLOWED` (CHA-123, CHA-125): the conversation gate refuses the pair.
pub fn not_allowed() -> AppError {
    AppError::forbidden(codes::CHAT_NOT_ALLOWED, "")
}

/// 429 `RATE_LIMITED` with the seconds until the window resets (`retryAfterSeconds`, at least 1).
pub fn rate_limited(retry_after: Duration) -> AppError {
    AppError::rate_limited_for(retry_after)
}
