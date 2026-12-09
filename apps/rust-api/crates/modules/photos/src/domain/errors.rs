//! Refusals of the photos module over the shared codes.

use oxb_kernel_core::{AppError, codes};

/// 400 `PHOTOS_MAX`.
pub fn photos_max() -> AppError {
    AppError::bad_request(codes::PHOTOS_MAX, "a gallery holds at most 9 photos")
}

/// 400 `PHOTO_INVALID`.
pub fn photo_invalid() -> AppError {
    AppError::bad_request(
        codes::PHOTO_INVALID,
        "JPEG, PNG, WebP or HEIC up to 10 MB, smallest side 320 px",
    )
}

/// 400 `INVALID_ORDER`.
pub fn invalid_order() -> AppError {
    AppError::bad_request(codes::INVALID_ORDER, "the order must list every photo once")
}

/// 404 `NOT_FOUND`.
pub fn not_found() -> AppError {
    AppError::not_found("")
}

/// 409 `FILE_UNAVAILABLE`.
pub fn file_unavailable() -> AppError {
    AppError::conflict(codes::FILE_UNAVAILABLE, "the upload is not available")
}
