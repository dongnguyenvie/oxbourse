//! The `Idempotency-Key` header of a money-moving operation (XAP-2).

use axum::http::HeaderMap;
use oxb_kernel_core::AppError;
use oxb_kernel_core::validate::invalid;

/// The header name.
pub const IDEMPOTENCY_KEY: &str = "Idempotency-Key";

/// The `Idempotency-Key` header: present, 1..=128 printable ASCII characters, else 422
/// `VALIDATION_FAILED` at `header.Idempotency-Key` (XAP-2).
pub fn idempotency_key(headers: &HeaderMap) -> Result<String, AppError> {
    let location = "header.Idempotency-Key";
    let value = headers
        .get(IDEMPOTENCY_KEY)
        .ok_or_else(|| invalid(location, "required"))?
        .to_str()
        .map_err(|_| invalid(location, "expected printable ASCII"))?;
    let ok = (1..=128).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic());
    if !ok {
        return Err(invalid(
            location,
            "expected 1 to 128 printable ASCII characters",
        ));
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(value: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(IDEMPOTENCY_KEY, HeaderValue::from_str(value).unwrap());
        h
    }

    #[test]
    fn key_bounds() {
        assert_eq!(idempotency_key(&headers("a-1")).unwrap(), "a-1");
        assert!(idempotency_key(&headers(&"k".repeat(128))).is_ok());
        for bad in [
            HeaderMap::new(),
            headers(""),
            headers("a b"),
            headers(&"k".repeat(129)),
        ] {
            let e = idempotency_key(&bad).unwrap_err();
            assert_eq!(e.status(), 422);
            assert_eq!(
                e.details()[0].location.as_deref(),
                Some("header.Idempotency-Key")
            );
        }
    }
}
