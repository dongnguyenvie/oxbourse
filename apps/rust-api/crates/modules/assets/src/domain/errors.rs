//! Refusals of the assets module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, FieldError};

use super::Invalid;

/// 404 `NOT_FOUND`: no such asset.
pub fn asset_not_found() -> AppError {
    AppError::not_found("asset not found")
}

/// 404 `NOT_FOUND`: no such network of the asset.
pub fn network_not_found() -> AppError {
    AppError::not_found("network not found")
}

/// 422 `VALIDATION_FAILED` for the refused fields.
pub fn refused(invalid: Vec<Invalid>) -> AppError {
    AppError::validation(invalid.into_iter().map(|(l, m)| FieldError::new(l, m)))
}
