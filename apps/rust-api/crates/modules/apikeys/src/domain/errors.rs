//! Refusals of the apikeys module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, codes};

/// 401 with the given code: an unknown, revoked or refused key.
pub fn unauthenticated(code: &'static str, message: &str) -> AppError {
    AppError::new(401, code, message)
}

/// 400 `BAD_REQUEST`: `recvWindow` outside 1..=60 000.
pub fn invalid_recv_window() -> AppError {
    AppError::bad_request(codes::BAD_REQUEST, "recvWindow must be between 1 and 60000")
}

/// 401 `TIMESTAMP_OUT_OF_WINDOW`.
pub fn timestamp_out_of_window() -> AppError {
    AppError::new(
        401,
        codes::TIMESTAMP_OUT_OF_WINDOW,
        "the timestamp is outside recvWindow",
    )
}

/// 409 `API_KEY_LIMIT`.
pub fn api_key_limit() -> AppError {
    AppError::conflict(
        codes::API_KEY_LIMIT,
        "a member has at most 20 live API keys",
    )
}

/// 403 `IP_NOT_ALLOWED`.
pub fn ip_not_allowed() -> AppError {
    AppError::forbidden(
        codes::IP_NOT_ALLOWED,
        "this IP is not on the key's allow-list",
    )
}

/// 403 `SCOPE_REQUIRED`.
pub fn scope_required() -> AppError {
    AppError::forbidden(
        codes::SCOPE_REQUIRED,
        "the API key lacks the scope of this operation",
    )
}

/// 404 `NOT_FOUND`: no such API key of this member.
pub fn api_key_not_found() -> AppError {
    AppError::not_found("no such API key")
}
