//! Refusals of the ledger module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, FieldError, codes};

/// 404 `NOT_FOUND`: no such adjustment.
pub fn adjustment_not_found() -> AppError {
    AppError::not_found("no such ledger adjustment")
}

/// 409 `ADJUSTMENT_DECIDED`.
pub fn adjustment_decided() -> AppError {
    AppError::conflict(
        codes::ADJUSTMENT_DECIDED,
        "the adjustment is already decided",
    )
}

/// 403 `FOUR_EYES_REQUIRED` (the requester may not decide).
pub fn four_eyes_required() -> AppError {
    AppError::forbidden(
        codes::FOUR_EYES_REQUIRED,
        "the requester may not decide the adjustment",
    )
}

/// 409 `RESOURCE_VERSION_CONFLICT`: a key of a `post_many` batch was claimed by another
/// transaction meanwhile (LED-20); the caller's retry replays it.
pub fn batch_key_taken() -> AppError {
    AppError::conflict(
        codes::RESOURCE_VERSION_CONFLICT,
        "a ledger key of the batch was used meanwhile",
    )
}

/// 409 `RESOURCE_VERSION_CONFLICT`: a balance moved under its lock.
pub fn balance_moved() -> AppError {
    AppError::conflict(
        codes::RESOURCE_VERSION_CONFLICT,
        "ledger balance moved under its lock",
    )
}

/// 422 `VALIDATION_FAILED` on one field.
pub fn field(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}
