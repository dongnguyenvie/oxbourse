//! The canonical payloads of the two API signing styles (XAP-7, XAP-30): what a client signed,
//! rebuilt from the request before the apikeys module verifies it.

/// The native payload: `timestamp + METHOD + path?query + body` (XAP-7).
pub fn native_payload(timestamp: i64, method: &str, path_and_query: &str, body: &str) -> String {
    format!(
        "{timestamp}{}{path_and_query}{body}",
        method.to_ascii_uppercase()
    )
}

/// The compat payload: the raw query string without its `signature` parameter, followed by the
/// body (XAP-7, XAP-30). Returns the payload and the `signature` value when the query has one.
pub fn compat_payload(raw_query: &str, body: &str) -> (String, Option<String>) {
    let mut signature = None;
    let kept: Vec<&str> = raw_query
        .split('&')
        .filter(|pair| {
            if let Some(v) = pair.strip_prefix("signature=") {
                signature = Some(v.to_owned());
                false
            } else {
                !pair.is_empty()
            }
        })
        .collect();
    (format!("{}{body}", kept.join("&")), signature)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payloads() {
        // XAP-7: timestamp + upper-cased method + path?query + body
        assert_eq!(
            native_payload(
                1_700_000_000_000,
                "post",
                "/v1/spot/orders?x=1",
                "{\"a\":1}"
            ),
            "1700000000000POST/v1/spot/orders?x=1{\"a\":1}"
        );
        assert_eq!(native_payload(5, "GET", "/v1/a", ""), "5GET/v1/a");
        // XAP-30: the query without its signature, wherever it stands, then the body
        assert_eq!(
            compat_payload("symbol=BTCUSDT&timestamp=5&signature=abc", ""),
            (
                "symbol=BTCUSDT&timestamp=5".to_owned(),
                Some("abc".to_owned())
            )
        );
        assert_eq!(
            compat_payload("signature=abc&symbol=BTCUSDT", "side=BUY"),
            ("symbol=BTCUSDTside=BUY".to_owned(), Some("abc".to_owned()))
        );
        assert_eq!(compat_payload("a=1&&b=2", ""), ("a=1&b=2".to_owned(), None));
        assert_eq!(compat_payload("", ""), (String::new(), None));
    }
}
