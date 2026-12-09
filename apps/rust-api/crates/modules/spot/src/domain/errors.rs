//! Refusals of the spot module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, FieldError, codes};

/// 404 `UNKNOWN_SYMBOL`: no such spot market.
pub fn unknown_symbol() -> AppError {
    AppError::new(404, codes::UNKNOWN_SYMBOL, "no such spot market")
}

/// 404 `UNKNOWN_SYMBOL`: the market is on no engine shard.
pub fn market_on_no_shard() -> AppError {
    AppError::new(
        404,
        codes::UNKNOWN_SYMBOL,
        "the market is on no engine shard",
    )
}

/// 409 `MARKET_HALTED` (SPT-9).
pub fn market_halted() -> AppError {
    AppError::conflict(codes::MARKET_HALTED, "the market is halted: cancels only")
}

/// 503 `ENGINE_BUSY` (SPT-26, EXC-28).
pub fn engine_busy() -> AppError {
    AppError::new(
        503,
        codes::ENGINE_BUSY,
        "the matching engine is busy; try again",
    )
}

/// 409 `IDEMPOTENCY_CONFLICT`: the key was used for another order.
pub fn order_key_reused() -> AppError {
    AppError::conflict(
        codes::IDEMPOTENCY_CONFLICT,
        "this Idempotency-Key was used for another order",
    )
}

/// 400 `INVALID_LOT`: the hold does not fit the ledger amount.
pub fn order_too_large() -> AppError {
    AppError::bad_request(codes::INVALID_LOT, "the order is too large")
}

/// 422 `VALIDATION_FAILED`: the client order id belongs to an open order.
pub fn client_order_id_in_use() -> AppError {
    field("body.clientOrderId", "already used by an open order")
}

/// 409 `ORDER_NOT_OPEN`.
pub fn order_not_open() -> AppError {
    AppError::conflict(codes::ORDER_NOT_OPEN, "the order is not open")
}

/// 409 `MARKET_EXISTS`.
pub fn market_exists() -> AppError {
    AppError::conflict(codes::MARKET_EXISTS, "a market with that symbol exists")
}

/// 422 `VALIDATION_FAILED`: tick and step sizes that make no whole minor units (SPT-10).
pub fn invalid_market_sizes() -> AppError {
    field(
        "body.stepSize",
        "tick and step sizes that make whole minor units (SPT-10)",
    )
}

/// 404 `NOT_FOUND`: no such order of the member.
pub fn order_not_found() -> AppError {
    AppError::not_found("no such order")
}

/// 404 `NOT_FOUND`: no market-maker bot is wired.
pub fn mm_bot_not_configured() -> AppError {
    AppError::not_found("the market-maker bot is not configured")
}

/// 400 with the given filter code.
pub fn filter(code: &'static str, message: &str) -> AppError {
    AppError::bad_request(code, message.to_owned())
}

/// 422 `VALIDATION_FAILED` on one field.
pub fn field(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}
