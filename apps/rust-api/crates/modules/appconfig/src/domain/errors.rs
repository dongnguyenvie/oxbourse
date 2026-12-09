//! Refusals of the appconfig module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, codes};

/// 400 `INVALID_VERSION`.
pub fn invalid_version() -> AppError {
    AppError::bad_request(codes::INVALID_VERSION, "invalid version")
}

/// 400 `VERSION_EXISTS`.
pub fn version_exists() -> AppError {
    AppError::bad_request(codes::VERSION_EXISTS, "version already published")
}
