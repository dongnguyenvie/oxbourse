//! Refusals of the paper module over the shared codes (ENG-585).

use std::time::Duration;

use oxb_kernel_core::{AppError, codes};

/// 429 `RATE_LIMITED`: the next claim is `wait` away (PAP-1).
pub fn claim_too_soon(wait: Duration) -> AppError {
    AppError::rate_limited_for(wait)
}

/// 409 `OPERATION_IN_PROGRESS`: an open order or position still locks paper funds (PAP-6).
pub fn funds_locked() -> AppError {
    AppError::conflict(
        codes::OPERATION_IN_PROGRESS,
        "paper funds are locked by open orders",
    )
}

/// 409 `OPERATION_IN_PROGRESS`: an unsettled paper binary stake (PAP-6).
pub fn stake_open() -> AppError {
    AppError::conflict(codes::OPERATION_IN_PROGRESS, "a paper binary stake is open")
}
