//! Refusals of the wallet module over the shared codes (WAL-20..29, SEC-9).

use oxb_kernel_core::{AppError, codes};

/// 403 `STEP_UP_REQUIRED`: no verified step-up code within the last 5 minutes (SEC-9).
pub fn step_up_required() -> AppError {
    AppError::forbidden(codes::STEP_UP_REQUIRED, "a fresh email step-up is required")
}

/// 400 `INVALID_ADDRESS`: not `0x` + 40 hex digits, a wrong EIP-55 checksum, or the zero address.
pub fn invalid_address() -> AppError {
    AppError::bad_request(codes::INVALID_ADDRESS, "invalid address")
}

/// 400 `INVALID_AMOUNT`: not a positive decimal in the asset's scale.
pub fn invalid_amount() -> AppError {
    AppError::bad_request(codes::INVALID_AMOUNT, "invalid amount")
}

/// 422 `AMOUNT_PRECISION`: the amount does not convert exactly to the token's decimals (WAL-3).
pub fn amount_precision() -> AppError {
    AppError::new(
        422,
        codes::AMOUNT_PRECISION,
        "amount has more decimals than the token",
    )
}

/// 404 `NOT_FOUND` for an unknown asset or one without a network on the chain.
pub fn asset_not_found() -> AppError {
    AppError::not_found("asset or network not found")
}

/// 422 `WITHDRAW_DISABLED`: the asset or its network does not take withdrawals (WAL-4, WAL-26).
pub fn withdraw_disabled() -> AppError {
    AppError::new(422, codes::WITHDRAW_DISABLED, "withdrawals are disabled")
}

/// 403 `WITHDRAWALS_DISABLED_DEMO`: the demo faucet is on, so nothing leaves on chain (FCT-12).
pub fn withdrawals_disabled_demo() -> AppError {
    AppError::forbidden(
        codes::WITHDRAWALS_DISABLED_DEMO,
        "on-chain withdrawals are disabled on this demo deploy",
    )
}

/// 422 `AMOUNT_OUT_OF_RANGE`: below the network's minimum or above its maximum (WAL-20).
pub fn amount_out_of_range() -> AppError {
    AppError::new(
        422,
        codes::AMOUNT_OUT_OF_RANGE,
        "amount below the minimum or above the maximum",
    )
}

/// 422 `WITHDRAW_LIMIT_EXCEEDED`: the member's daily limit of the asset (WAL-28).
pub fn withdraw_limit_exceeded() -> AppError {
    AppError::new(
        422,
        codes::WITHDRAW_LIMIT_EXCEEDED,
        "daily withdrawal limit exceeded",
    )
}

/// 422 `ADDRESS_NOT_WHITELISTED`: the whitelist is on and the address is not on it, or not yet
/// usable (WAL-29).
pub fn address_not_whitelisted() -> AppError {
    AppError::new(
        422,
        codes::ADDRESS_NOT_WHITELISTED,
        "address not on the whitelist or not usable yet",
    )
}

/// 409 `IDEMPOTENCY_CONFLICT`: the key was used for a different request (LED-20, WAL-25).
pub fn idempotency_conflict() -> AppError {
    AppError::conflict(
        codes::IDEMPOTENCY_CONFLICT,
        "idempotency key used with another request",
    )
}

/// 409 `WITHDRAWAL_NOT_PENDING`: the withdrawal is not waiting for this action (WAL-21).
pub fn withdrawal_not_pending() -> AppError {
    AppError::conflict(
        codes::WITHDRAWAL_NOT_PENDING,
        "withdrawal is not waiting for this action",
    )
}

/// 409 `SECOND_APPROVER_REQUIRED`: four-eyes, the first approver cannot approve again (XAD-30).
pub fn second_approver_required() -> AppError {
    AppError::conflict(
        codes::SECOND_APPROVER_REQUIRED,
        "a second staff member must approve",
    )
}

/// 409 `ADDRESS_EXISTS`: the address is already on the member's whitelist (WAL-29).
pub fn address_exists() -> AppError {
    AppError::conflict(codes::ADDRESS_EXISTS, "address already on the whitelist")
}

/// 422 `WHITELIST_FULL`: the member has [`super::WHITELIST_MAX`] addresses (WAL-29).
pub fn whitelist_full() -> AppError {
    AppError::new(422, codes::WHITELIST_FULL, "too many whitelisted addresses")
}

/// 400 `REASON_REQUIRED`: a rejection carries a reason (XAD-30).
pub fn reason_required() -> AppError {
    AppError::bad_request(codes::REASON_REQUIRED, "a reason is required")
}

/// 422 `DEPOSIT_DISABLED`: the asset is disabled or none of its networks takes deposits (WAL-4).
pub fn deposit_disabled() -> AppError {
    AppError::new(422, codes::DEPOSIT_DISABLED, "deposits are disabled")
}

/// 503 `DEPOSIT_UNAVAILABLE`: no valid `WALLET_DEPOSIT_XPUB` is configured, or a stored address
/// no longer matches it (WAL-10).
pub fn deposit_unavailable() -> AppError {
    AppError::new(
        503,
        codes::DEPOSIT_UNAVAILABLE,
        "deposit addresses are unavailable",
    )
}

/// 404 `NOT_FOUND` for an unknown withdrawal.
pub fn withdrawal_not_found() -> AppError {
    AppError::not_found("withdrawal not found")
}

/// 404 `NOT_FOUND` for an unknown whitelisted address (WAL-29).
pub fn address_not_found() -> AppError {
    AppError::not_found("address not found")
}

/// 403 `PERMISSION_REQUIRED`: the staff role does not grant the permission.
pub fn permission_required() -> AppError {
    AppError::forbidden(codes::PERMISSION_REQUIRED, "")
}

/// 401: a member id of a principal that does not parse is not a member.
pub fn invalid_member_id() -> AppError {
    AppError::unauthenticated("invalid member id")
}
