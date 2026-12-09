//! Refusals of the marketdata module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, FieldError};

/// 422 `VALIDATION_FAILED` for the refused query fields.
pub fn invalid_query(bad: Vec<FieldError>) -> AppError {
    AppError::validation(bad)
}

/// 422 `VALIDATION_FAILED`: the range holds more than `max` candles.
pub fn too_many_candles(max: i64) -> AppError {
    AppError::validation([FieldError::new(
        "query.to",
        format!("at most {max} candles per call"),
    )])
}
