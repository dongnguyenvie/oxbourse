//! Refusals of the futures module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, codes};

/// 404 `UNKNOWN_SYMBOL`: no such futures market.
pub fn unknown_symbol() -> AppError {
    AppError::new(404, codes::UNKNOWN_SYMBOL, "no such futures market")
}

/// 404 `UNKNOWN_SYMBOL`: there is no futures market at all.
pub fn no_market() -> AppError {
    AppError::new(404, codes::UNKNOWN_SYMBOL, "no futures market")
}

/// 404 `UNKNOWN_SYMBOL`: the market is on no engine shard.
pub fn market_on_no_shard() -> AppError {
    AppError::new(
        404,
        codes::UNKNOWN_SYMBOL,
        "the market is on no engine shard",
    )
}

/// 409 `MARKET_REDUCE_ONLY`.
pub fn market_reduce_only() -> AppError {
    AppError::conflict(
        codes::MARKET_REDUCE_ONLY,
        "the market takes reduce-only orders only",
    )
}

/// 409 `MARKET_HALTED`.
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

/// 503 `ENGINE_UNAVAILABLE`: the event log failed with `cause`.
pub fn engine_unavailable(cause: impl std::fmt::Display) -> AppError {
    AppError::new(
        503,
        codes::ENGINE_UNAVAILABLE,
        "the risk service's logs are not reachable; try again",
    )
    .wrap(cause.to_string())
}

/// 409 `NO_MARK_PRICE`: the market has neither a mark nor a last price.
pub fn no_mark_price() -> AppError {
    AppError::conflict(
        codes::NO_MARK_PRICE,
        "no mark or last price for the market yet",
    )
}

/// 409 `NO_MARK_PRICE`: an order that needs a reference price has none.
pub fn no_reference_price() -> AppError {
    AppError::conflict(
        codes::NO_MARK_PRICE,
        "no mark or last price yet: place a limit order",
    )
}

/// 404: the member has no such order.
pub fn order_not_found() -> AppError {
    AppError::not_found("no such order")
}

/// 409 `ORDER_NOT_OPEN`.
pub fn order_not_open() -> AppError {
    AppError::conflict(codes::ORDER_NOT_OPEN, "the order is not open")
}

/// 409 `IDEMPOTENCY_CONFLICT`: the key was used for another order.
pub fn order_key_reused() -> AppError {
    AppError::conflict(
        codes::IDEMPOTENCY_CONFLICT,
        "this Idempotency-Key was used for another order",
    )
}

/// 409 `IDEMPOTENCY_CONFLICT`: the key was used for another margin or leverage change.
pub fn change_key_reused() -> AppError {
    AppError::conflict(
        codes::IDEMPOTENCY_CONFLICT,
        "this Idempotency-Key was used for another change",
    )
}

/// 409 `NO_POSITION`.
pub fn no_position() -> AppError {
    AppError::conflict(codes::NO_POSITION, "no open position on this market")
}

/// 409 `MARGIN_TYPE_CROSS`: a cross position's margin is the account's (RSK-51).
pub fn cross_margin() -> AppError {
    AppError::conflict(
        codes::MARGIN_TYPE_CROSS,
        "margin is added to or removed from isolated positions only",
    )
}

/// 409 `MARGIN_TYPE_LOCKED`.
pub fn margin_type_locked() -> AppError {
    AppError::conflict(
        codes::MARGIN_TYPE_LOCKED,
        "close the position and cancel the open orders on this market first",
    )
}

/// 400 `INSUFFICIENT_MARGIN`: the engine refused the request (RSK-7).
pub fn insufficient_margin() -> AppError {
    insufficient("free collateral or margin does not cover the request")
}

/// 400 `INSUFFICIENT_MARGIN`: more margin moved than the position allows.
pub fn margin_amount_too_high() -> AppError {
    insufficient("the amount is above what the position allows")
}

/// 400 `INSUFFICIENT_MARGIN`: the order margin cannot be held.
pub fn order_margin_not_covered() -> AppError {
    insufficient("free collateral does not cover the order margin")
}

/// 400 `INSUFFICIENT_MARGIN`: the open orders cannot be re-held at the new leverage.
pub fn open_orders_not_covered() -> AppError {
    insufficient("free collateral does not cover the open orders at this leverage")
}

/// 400 `INSUFFICIENT_MARGIN`: a lower leverage needs margin the wallet does not have.
pub fn top_up_not_covered() -> AppError {
    insufficient("free collateral does not cover the margin top-up")
}

fn insufficient(message: &'static str) -> AppError {
    AppError::bad_request(codes::INSUFFICIENT_MARGIN, message)
}

/// 400 `LEVERAGE_TOO_HIGH` (RSK-10).
pub fn leverage_too_high() -> AppError {
    AppError::bad_request(
        codes::LEVERAGE_TOO_HIGH,
        "leverage above the max of the position's bracket",
    )
}

/// 400 `REDUCE_ONLY_REJECTED` (FUT-9).
pub fn reduce_only_rejected() -> AppError {
    AppError::bad_request(
        codes::REDUCE_ONLY_REJECTED,
        "a reduce-only order must reduce the open position",
    )
}

/// 400 `WOULD_IMMEDIATELY_TRIGGER`.
pub fn would_immediately_trigger() -> AppError {
    AppError::bad_request(
        codes::WOULD_IMMEDIATELY_TRIGGER,
        "the stop price is already reached: the order would trigger at once",
    )
}

/// 400 `INVALID_LOT`: the hold does not fit the ledger amount.
pub fn order_too_large() -> AppError {
    AppError::bad_request(codes::INVALID_LOT, "the order size is too large")
}

/// 400 with the code of the order filter that failed (FUT-9): tick, lot or notional.
pub fn order_filter(code: &'static str, message: &str) -> AppError {
    AppError::bad_request(code, message.to_owned())
}
