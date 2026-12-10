//! Refusals of the copytrading module over the shared codes (ENG-585).

use oxb_kernel_core::{AppError, FieldError, codes};

/// 404: the member never applied to lead.
pub fn no_lead_application() -> AppError {
    AppError::not_found("no lead application")
}

/// 404: no application with this id.
pub fn application_not_found() -> AppError {
    AppError::not_found("no such application")
}

/// 409 `LEAD_APPLICATION_DECIDED` (CPY-50).
pub fn application_decided() -> AppError {
    AppError::conflict(
        codes::LEAD_APPLICATION_DECIDED,
        "the application is already decided",
    )
}

/// 409 `LEAD_APPLICATION_PENDING` (CPY-2).
pub fn application_pending() -> AppError {
    AppError::conflict(
        codes::LEAD_APPLICATION_PENDING,
        "an application is already waiting for staff",
    )
}

/// 409 `LEAD_ALREADY`.
pub fn already_lead() -> AppError {
    AppError::conflict(codes::LEAD_ALREADY, "the member already is a lead trader")
}

/// 409 `LEAD_NICKNAME_TAKEN`.
pub fn nickname_taken() -> AppError {
    AppError::conflict(codes::LEAD_NICKNAME_TAKEN, "the nickname is taken")
}

/// 403 `LEAD_NOT_ELIGIBLE` (CPY-1), one detail per requirement not met.
pub fn not_eligible(unmet: impl IntoIterator<Item = &'static str>) -> AppError {
    AppError::forbidden(
        codes::LEAD_NOT_ELIGIBLE,
        "the lead trader requirements are not met",
    )
    .with_details(unmet.into_iter().map(|m| FieldError::new("body", m)))
}

/// 404: the member leads no portfolio.
pub fn no_lead_portfolio() -> AppError {
    AppError::not_found("no lead portfolio")
}

/// 404: no portfolio with this id.
pub fn portfolio_not_found() -> AppError {
    AppError::not_found("no such lead portfolio")
}

/// 404: no lead trader with this portfolio id.
pub fn lead_trader_not_found() -> AppError {
    AppError::not_found("no such lead trader")
}

/// 404: the lead portfolio holds nothing on the symbol.
pub fn no_lead_position() -> AppError {
    AppError::not_found("no open position on the symbol")
}

/// 404: the member has no open copy wallet on the portfolio.
pub fn no_copy_wallet() -> AppError {
    AppError::not_found("no copy wallet on this portfolio")
}

/// 404: no copy wallet with this id.
pub fn copy_wallet_not_found() -> AppError {
    AppError::not_found("no such copy wallet")
}

/// 409 `COPY_NOT_ACTIVE`: the wallet is detached.
pub fn copy_not_active() -> AppError {
    AppError::conflict(codes::COPY_NOT_ACTIVE, "the copy wallet no longer copies")
}

/// 403 `COPY_OWN_PORTFOLIO`.
pub fn own_portfolio() -> AppError {
    AppError::forbidden(
        codes::COPY_OWN_PORTFOLIO,
        "a lead trader cannot copy their own portfolio",
    )
}

/// 409 `COPY_PORTFOLIO_SUSPENDED`: a suspended lead takes no new copiers (CPY-75).
pub fn lead_suspended() -> AppError {
    AppError::conflict(
        codes::COPY_PORTFOLIO_SUSPENDED,
        "the lead trader is suspended",
    )
}

/// 409 `COPY_PORTFOLIO_SUSPENDED`: a suspended lead only reduces (CPY-75).
pub fn suspended_reduces_only() -> AppError {
    AppError::conflict(
        codes::COPY_PORTFOLIO_SUSPENDED,
        "the lead portfolio is suspended: only reducing orders",
    )
}

/// 403 `COPY_INVITE_REQUIRED`.
pub fn invite_required() -> AppError {
    AppError::forbidden(
        codes::COPY_INVITE_REQUIRED,
        "the portfolio is private: the invite code is missing or wrong",
    )
}

/// 409 `COPY_ALREADY_FOLLOWING`.
pub fn already_following() -> AppError {
    AppError::conflict(
        codes::COPY_ALREADY_FOLLOWING,
        "the member already follows this portfolio",
    )
}

/// 409 `COPY_FOLLOW_LIMIT`.
pub fn follow_limit() -> AppError {
    AppError::conflict(
        codes::COPY_FOLLOW_LIMIT,
        "a member follows at most 10 portfolios",
    )
}

/// 409 `COPY_PORTFOLIO_FULL`.
pub fn portfolio_full() -> AppError {
    AppError::conflict(
        codes::COPY_PORTFOLIO_FULL,
        "the portfolio has all the copiers it takes",
    )
}

/// 422 `COPY_AMOUNT_TOO_LOW`.
pub fn amount_too_low() -> AppError {
    AppError::new(
        422,
        codes::COPY_AMOUNT_TOO_LOW,
        "the amount is below the portfolio's minimum copy amount",
    )
}

/// 409 `IDEMPOTENCY_CONFLICT`: the key was used for another transfer.
pub fn transfer_key_reused() -> AppError {
    AppError::conflict(
        codes::IDEMPOTENCY_CONFLICT,
        "the idempotency key was used for another transfer",
    )
}

/// 422 `COPY_WITHDRAW_LIMIT`: only `free` can leave the lead portfolio now.
pub fn withdraw_limit(free: impl std::fmt::Display) -> AppError {
    AppError::new(
        422,
        codes::COPY_WITHDRAW_LIMIT,
        format!("at most {free} can leave the lead portfolio now"),
    )
}
