//! Refusals of the safety module over the shared codes.

use oxb_kernel_core::{AppError, codes};

/// 400 `INVALID_TARGET`: the target is the actor.
pub fn invalid_target() -> AppError {
    AppError::bad_request(codes::INVALID_TARGET, "you cannot do that to yourself")
}

/// 400 `DETAILS_REQUIRED`: reason OTHER needs a note.
pub fn details_required() -> AppError {
    AppError::bad_request(
        codes::DETAILS_REQUIRED,
        "a note is required for this reason",
    )
}

/// 404 `NOT_FOUND`.
pub fn not_found() -> AppError {
    AppError::not_found("")
}
