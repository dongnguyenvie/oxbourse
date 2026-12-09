//! The refusals of the binary module (ENG-585): constructors over the shared codes.

use oxb_kernel_core::{AppError, codes};

/// The round takes no order now: not `open`, past `locks_at`, or its symbol is disabled (BIN-10).
#[must_use]
pub fn round_not_open() -> AppError {
    AppError::new(409, codes::ROUND_NOT_OPEN, "the round is not open for bets")
}

/// The stake is outside `min_stake..=max_stake` of the symbol (BIN-10).
#[must_use]
pub fn stake_out_of_limits(min: i128, max: i128) -> AppError {
    AppError::new(
        422,
        codes::STAKE_OUT_OF_LIMITS,
        "the stake is outside the limits of the symbol",
    )
    .with_extra("min", min.to_string())
    .with_extra("max", max.to_string())
}

/// The order would push the round's exposure past the symbol's limit (BIN-15).
#[must_use]
pub fn exposure_limit() -> AppError {
    AppError::new(
        422,
        codes::BINARY_EXPOSURE_LIMIT,
        "the round's exposure limit would be exceeded",
    )
}

/// The idempotency key was used with another order (LED-20).
#[must_use]
pub fn idempotency_conflict() -> AppError {
    AppError::conflict(
        codes::IDEMPOTENCY_CONFLICT,
        "the idempotency key was used with another order",
    )
}
