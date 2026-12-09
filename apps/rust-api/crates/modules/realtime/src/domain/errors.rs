//! Refusals of the realtime module over the shared codes (ENG-585).

use oxb_kernel_core::AppError;

/// 401 `UNAUTHENTICATED`: the socket token does not resolve to a live session.
pub fn invalid_token() -> AppError {
    AppError::unauthenticated("invalid token")
}
