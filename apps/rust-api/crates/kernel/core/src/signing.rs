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
    #[test]
    #[ignore = "test ticket: unit: native and compat payloads (XAP-7, XAP-30)"]
    fn payloads() {}
}
