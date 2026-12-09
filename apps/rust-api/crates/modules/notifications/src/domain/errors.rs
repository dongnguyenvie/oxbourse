//! Refusals of the notifications module over the shared codes.

use oxb_kernel_core::{AppError, codes};

/// 400 `INVALID_PUSH_TOKEN`: not an Expo push token.
pub fn invalid_push_token() -> AppError {
    AppError::bad_request(codes::INVALID_PUSH_TOKEN, "invalid push token")
}

/// 400 `CAMPAIGN_NOT_FOUND`.
pub fn campaign_not_found() -> AppError {
    AppError::bad_request(codes::CAMPAIGN_NOT_FOUND, "campaign not found")
}

/// 400 `CAMPAIGN_NOT_EDITABLE`: the status does not allow the change.
pub fn campaign_not_editable() -> AppError {
    AppError::bad_request(
        codes::CAMPAIGN_NOT_EDITABLE,
        "campaign cannot be changed now",
    )
}

/// 400 `INVALID_SCHEDULE`: in the past or too far ahead.
pub fn invalid_schedule() -> AppError {
    AppError::bad_request(codes::INVALID_SCHEDULE, "invalid schedule")
}

/// 400 `NO_TEST_RECIPIENT`: the admin has no address.
pub fn no_test_recipient() -> AppError {
    AppError::bad_request(codes::NO_TEST_RECIPIENT, "no test recipient")
}
