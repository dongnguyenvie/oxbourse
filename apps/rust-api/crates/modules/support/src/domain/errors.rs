//! Refusals of the support module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, codes};

/// 400 `EMAIL_REQUIRED`: a guest request names an email.
pub fn email_required() -> AppError {
    AppError::bad_request(codes::EMAIL_REQUIRED, "an email is required")
}

/// 404 `NOT_FOUND`.
pub fn not_found() -> AppError {
    AppError::not_found("support request not found")
}

/// 400 `ALREADY_CLOSED`.
pub fn already_closed() -> AppError {
    AppError::bad_request(codes::ALREADY_CLOSED, "the request is already closed")
}

/// 400 `NOTE_REQUIRED`.
pub fn note_required() -> AppError {
    AppError::bad_request(codes::NOTE_REQUIRED, "a note is required")
}

/// 400 `NO_RECIPIENT`.
pub fn no_recipient() -> AppError {
    AppError::bad_request(
        codes::NO_RECIPIENT,
        "the request has no recipient to reply to",
    )
}

/// 400 `INVALID_ATTACHMENT`.
pub fn invalid_attachment() -> AppError {
    AppError::bad_request(codes::INVALID_ATTACHMENT, "invalid attachment")
}

/// 400 `INVALID_EMAIL`.
pub fn invalid_email() -> AppError {
    AppError::bad_request(codes::INVALID_EMAIL, "invalid email")
}

/// 400 `VALIDATION_FAILED`: the message is outside 10..=2000 characters.
pub fn invalid_message() -> AppError {
    AppError::bad_request(
        codes::VALIDATION_FAILED,
        "message must be 10 to 2000 characters",
    )
}

/// 400 `VALIDATION_FAILED`: the staff note is too long.
pub fn note_too_long() -> AppError {
    AppError::bad_request(codes::VALIDATION_FAILED, "note is too long")
}

/// 400 `INVALID_CURSOR`.
pub fn invalid_cursor() -> AppError {
    AppError::bad_request(codes::INVALID_CURSOR, "invalid cursor")
}

/// 403 `PERMISSION_REQUIRED`.
pub fn permission_required() -> AppError {
    AppError::forbidden(codes::PERMISSION_REQUIRED, "permission required")
}
