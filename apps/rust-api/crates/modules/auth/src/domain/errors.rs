//! Refusals of the auth module over the shared codes. Each phase adds its own functions here.

use oxb_kernel_core::{AppError, codes};

/// 401 `SESSION_REVOKED`.
pub fn session_revoked() -> AppError {
    AppError::new(401, codes::SESSION_REVOKED, "session revoked")
}

/// 403 `CONSENT_REQUIRED`.
pub fn consent_required() -> AppError {
    AppError::forbidden(codes::CONSENT_REQUIRED, "consent required")
}

/// 403 `CONSENT_OUTDATED`.
pub fn consent_outdated() -> AppError {
    AppError::forbidden(codes::CONSENT_OUTDATED, "consent outdated")
}

/// 401 `UNAUTHENTICATED` for a token that does not verify.
pub fn invalid_access_token() -> AppError {
    AppError::unauthenticated("invalid or expired access token")
}

/// 401 `UNAUTHENTICATED` for a session that ended (ACC-36).
pub fn session_ended() -> AppError {
    AppError::unauthenticated("session ended")
}

/// 400 `INVALID_EMAIL`.
pub fn invalid_email() -> AppError {
    AppError::bad_request(codes::INVALID_EMAIL, "invalid email")
}

/// 400 `OTP_EXPIRED`: unknown, expired, used or of the other kind.
pub fn otp_expired() -> AppError {
    AppError::bad_request(codes::OTP_EXPIRED, "code expired")
}

/// 400 `OTP_INVALID` (the caller adds `attemptsLeft`).
pub fn otp_invalid() -> AppError {
    AppError::bad_request(codes::OTP_INVALID, "wrong code")
}

/// 400 `OTP_LOCKED`.
pub fn otp_locked() -> AppError {
    AppError::bad_request(codes::OTP_LOCKED, "too many wrong codes")
}

/// 429 `OTP_COOLDOWN` (the caller adds `retryAfterSeconds`).
pub fn otp_cooldown() -> AppError {
    AppError::new(
        429,
        codes::OTP_COOLDOWN,
        "wait before asking for a new code",
    )
}

/// 429 `RATE_LIMITED` with its message (the caller adds `retryAfterSeconds`).
pub fn otp_rate_limited() -> AppError {
    AppError::new(429, codes::RATE_LIMITED, "too many requests")
}

/// 401 `INVALID_ID_TOKEN`.
pub fn invalid_id_token() -> AppError {
    AppError::new(401, codes::INVALID_ID_TOKEN, "invalid identity token")
}

/// 409 `IDENTITY_IN_USE`.
pub fn identity_in_use() -> AppError {
    AppError::conflict(codes::IDENTITY_IN_USE, "identity in use")
}

/// 403 `ACCOUNT_BANNED`.
pub fn account_banned() -> AppError {
    AppError::forbidden(codes::ACCOUNT_BANNED, "account banned")
}

/// 403 `ACCOUNT_PENDING_DELETION` (the caller adds `purgeAt` and `restoreToken`).
pub fn account_pending_deletion() -> AppError {
    AppError::forbidden(codes::ACCOUNT_PENDING_DELETION, "account pending deletion")
}

/// 400 `EMAIL_REQUIRED`: a step-up code goes to the member's email, and the account has none
/// (SEC-9).
pub fn email_required() -> AppError {
    AppError::bad_request(codes::EMAIL_REQUIRED, "the account has no email")
}

/// 403 `AUTH_METHOD_DISABLED`: the method is switched off on this deployment (ACC-197).
pub fn auth_method_disabled() -> AppError {
    AppError::forbidden(codes::AUTH_METHOD_DISABLED, "sign-in method disabled")
}

/// 401 `INVALID_CREDENTIALS`: unknown email or wrong password, one answer for both (ACC-199).
pub fn invalid_credentials() -> AppError {
    AppError::new(401, codes::INVALID_CREDENTIALS, "invalid email or password")
}

/// 403 `INVALID_CREDENTIALS`: a wrong password re-entered by a signed-in member (ACC-201,
/// SEC-9); 403, not 401, so the client does not read it as an ended session.
pub fn wrong_password() -> AppError {
    AppError::forbidden(codes::INVALID_CREDENTIALS, "wrong password")
}

/// 422 `WEAK_PASSWORD`: shorter or longer than ACC-198 allows.
pub fn weak_password() -> AppError {
    AppError::new(422, codes::WEAK_PASSWORD, "password length out of bounds")
}

/// 409 `EMAIL_IN_USE`: a password sign-up for an address an account holds (ACC-200).
pub fn email_in_use() -> AppError {
    AppError::conflict(codes::EMAIL_IN_USE, "email in use")
}

/// 409 `PASSWORD_ALREADY_SET` (ACC-201).
pub fn password_already_set() -> AppError {
    AppError::conflict(codes::PASSWORD_ALREADY_SET, "password already set")
}

/// 409 `PASSWORD_NOT_SET` (ACC-202, SEC-9).
pub fn password_not_set() -> AppError {
    AppError::conflict(codes::PASSWORD_NOT_SET, "no password set")
}
