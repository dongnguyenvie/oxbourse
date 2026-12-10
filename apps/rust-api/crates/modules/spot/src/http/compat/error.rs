//! The compat error body `{ "code": <negative int>, "msg": "..." }` (XAP-30) and the table that
//! maps the native codes onto it.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use oxb_kernel_core::{AppError, codes};
use serde_json::json;

/// A compat refusal: the HTTP status and the `{ code, msg }` body.
#[derive(Debug)]
pub struct Fail {
    pub status: u16,
    pub code: i32,
    pub msg: String,
}

impl Fail {
    pub fn new(status: u16, code: i32, msg: impl Into<String>) -> Self {
        Self {
            status,
            code,
            msg: msg.into(),
        }
    }

    /// `-1102`: a mandatory parameter is missing or empty.
    pub fn missing(name: &str) -> Self {
        Self::new(
            400,
            -1102,
            format!("Mandatory parameter '{name}' was not sent, was empty/null, or malformed."),
        )
    }

    /// `-1100`: a parameter is malformed.
    pub fn illegal(name: &str) -> Self {
        Self::new(
            400,
            -1100,
            format!("Illegal characters found in parameter '{name}'."),
        )
    }
}

/// The documented code table (XAP-30): the native code → the compat code.
pub fn compat_code(code: &str) -> i32 {
    match code {
        codes::API_KEY_INVALID
        | codes::IP_NOT_ALLOWED
        | codes::SCOPE_REQUIRED
        | codes::CONSENT_REQUIRED => -2015,
        codes::TIMESTAMP_OUT_OF_WINDOW => -1021,
        codes::SIGNATURE_INVALID | codes::SIGNATURE_REPLAY => -1022,
        codes::RATE_LIMITED => -1003,
        codes::UNKNOWN_SYMBOL => -1121,
        codes::INVALID_TICK
        | codes::INVALID_LOT
        | codes::MIN_NOTIONAL
        | codes::PRICE_BAND
        | codes::MARKET_HALTED => -1013,
        codes::INSUFFICIENT_FUNDS | codes::IDEMPOTENCY_CONFLICT => -2010,
        codes::ORDER_NOT_OPEN => -2011,
        codes::NOT_FOUND => -2013,
        codes::ENGINE_BUSY | codes::ENGINE_UNAVAILABLE => -1008,
        codes::BAD_REQUEST | codes::VALIDATION_FAILED => -1100,
        _ => -1000,
    }
}

/// The message text of a compat error (XAP-33): the layout's own texts for the codes a ccxt client
/// classifies by message, the native message otherwise.
fn compat_msg(code: &str, native: &str) -> String {
    match code {
        codes::INVALID_TICK | codes::PRICE_BAND => {
            format!("Filter failure: PRICE_FILTER. {native}")
        }
        codes::INVALID_LOT => format!("Filter failure: LOT_SIZE. {native}"),
        codes::MIN_NOTIONAL => format!("Filter failure: NOTIONAL. {native}"),
        codes::INSUFFICIENT_FUNDS => {
            "Account has insufficient balance for requested action.".into()
        }
        codes::SCOPE_REQUIRED => "You are not authorized to execute this request.".into(),
        codes::CONSENT_REQUIRED => {
            "Consent required: accept the current Terms and Privacy to use this API key.".into()
        }
        codes::API_KEY_INVALID | codes::IP_NOT_ALLOWED => {
            "Invalid API-key, IP, or permissions for action.".into()
        }
        _ => native.to_string(),
    }
}

impl From<AppError> for Fail {
    fn from(e: AppError) -> Self {
        if e.status() == 500 {
            tracing::error!(error = %e, "compat: internal error");
            return Self::new(
                500,
                -1000,
                "An unknown error occurred while processing the request.",
            );
        }
        // the compat API answers 400 for every refusal that is not an auth, rate or server one
        let status = match e.status() {
            s @ (401 | 403 | 429 | 500..=599) => s,
            _ => 400,
        };
        let code = e.code();
        // -2015 is a 401 whatever the native status: the layout's 403 is its firewall (XAP-33)
        let status = if compat_code(code) == -2015 {
            401
        } else {
            status
        };
        Self::new(status, compat_code(code), compat_msg(code, e.message()))
    }
}

impl From<oxb_kernel_db::DbError> for Fail {
    fn from(e: oxb_kernel_db::DbError) -> Self {
        AppError::internal(e).into()
    }
}

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::BAD_REQUEST);
        (status, Json(json!({ "code": self.code, "msg": self.msg }))).into_response()
    }
}
