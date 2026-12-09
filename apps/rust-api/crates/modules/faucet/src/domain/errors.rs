//! Refusals of the faucet module over the shared codes (FCT-1..24, XAP-2, ENG-585).

use std::time::Duration;

use oxb_kernel_core::{AppError, codes};
use oxb_kernel_money::Amount;

/// 403 `FAUCET_DISABLED`: `DEMO_FAUCET_ENABLED` is off (FCT-1).
pub fn faucet_disabled() -> AppError {
    AppError::forbidden(codes::FAUCET_DISABLED, "the demo faucet is off")
}

/// 403 `FAUCET_PAUSED`: staff paused member top-ups (FCT-4).
pub fn faucet_paused() -> AppError {
    AppError::forbidden(codes::FAUCET_PAUSED, "the demo faucet is paused")
}

/// 422 `FAUCET_ASSET_UNAVAILABLE`: the asset is unknown, disabled or not in `FAUCET_LIMITS` (FCT-3).
pub fn asset_unavailable() -> AppError {
    AppError::new(
        422,
        codes::FAUCET_ASSET_UNAVAILABLE,
        "the faucet does not issue this asset",
    )
}

/// 422 `FAUCET_LIMIT_EXCEEDED` with the cap hit and what is left of it, as digit strings (FCT-10).
pub fn limit_exceeded(limit: Amount, remaining: Amount) -> AppError {
    AppError::new(
        422,
        codes::FAUCET_LIMIT_EXCEEDED,
        "the amount is above the faucet limit",
    )
    .with_extra("limit", limit.to_string())
    .with_extra("remaining", remaining.to_string())
}

/// 409 `IDEMPOTENCY_CONFLICT`: the key was used for another grant (LED-20).
pub fn idempotency_conflict() -> AppError {
    AppError::conflict(
        codes::IDEMPOTENCY_CONFLICT,
        "idempotency key used with another request",
    )
}

/// 404 `NOT_FOUND`: the member of a staff grant does not exist.
pub fn member_not_found() -> AppError {
    AppError::not_found("member not found")
}

/// 429 `RATE_LIMITED` with the wait before the next top-up (FCT-3).
pub fn rate_limited(wait: Duration) -> AppError {
    AppError::rate_limited_for(wait)
}

/// 403 `PERMISSION_REQUIRED`: the staff role does not grant the permission.
pub fn permission_required() -> AppError {
    AppError::forbidden(codes::PERMISSION_REQUIRED, "")
}

/// 401: a principal id that does not parse is not authenticated.
pub fn invalid_principal_id() -> AppError {
    AppError::unauthenticated("invalid principal id")
}
