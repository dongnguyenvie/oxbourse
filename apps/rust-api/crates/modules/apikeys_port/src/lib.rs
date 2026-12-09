//! `oxb_mod_apikeys_port`: what other modules may use of the apikeys module (trading-api.md XAP-3,
//! XAP-4, XAP-7, ENG-583): the signed request a consumer hands over, the principal it gets back and
//! the canonical payloads of the two signing styles. The check itself is
//! `oxb_mod_apikeys::SignedRequests::verify`, which a consumer reaches through the trait it declares
//! in its own crate.

#![deny(missing_docs)]

pub use oxb_kernel_core::enums::ApiKeyScope;
pub use uuid::Uuid;

/// The header carrying the public API key (XAP-7, XAP-30).
pub const HEADER_API_KEY: &str = "x-oxb-apikey";
/// The native timestamp header, milliseconds since the epoch (XAP-7).
pub const HEADER_TIMESTAMP: &str = "x-oxb-timestamp";
/// The native `recvWindow` header, milliseconds (XAP-7).
pub const HEADER_RECV_WINDOW: &str = "x-oxb-recv-window";
/// The native signature header, hex HMAC-SHA256 (XAP-7).
pub const HEADER_SIGNATURE: &str = "x-oxb-signature";

/// The rate-limit class of an operation (XAP-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RateClass {
    /// Placing and cancelling orders: 50/s, burst 100.
    Order,
    /// Every other call: 20/s.
    Other,
}

/// One signed request, as the consumer read it off the wire (XAP-7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedRequest {
    /// The public key (`X-OXB-APIKEY`).
    pub api_key: String,
    /// The signed timestamp, milliseconds since the epoch.
    pub timestamp: i64,
    /// The `recvWindow` in milliseconds; `None` is the default (5 000).
    pub recv_window: Option<i64>,
    /// The hex signature sent.
    pub signature: String,
    /// The canonical payload the client signed: [`native_payload`] or [`compat_payload`].
    pub payload: String,
    /// The client IP (`RequestContext`).
    pub client_ip: String,
    /// The rate-limit class of the operation.
    pub class: RateClass,
    /// The scope the operation needs: `Trade` for place and cancel, `Read` for reads (a `Trade`
    /// key may read).
    pub scope: ApiKeyScope,
}

/// A request authenticated by its API key header alone, with no signature: the listen key calls
/// of the compat user data stream (XAP-35). The key must exist, be unrevoked and allow the IP; the
/// rate limits and the scope apply as for a signed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRequest {
    /// The public key (`X-OXB-APIKEY`).
    pub api_key: String,
    /// The client IP (`RequestContext`).
    pub client_ip: String,
    /// The rate-limit class of the operation.
    pub class: RateClass,
    /// The scope the operation needs.
    pub scope: ApiKeyScope,
}

/// Who a verified signed request acts for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiPrincipal {
    /// The key's id.
    pub key_id: Uuid,
    /// The member the key belongs to.
    pub member_id: Uuid,
    /// The key's scopes.
    pub scopes: Vec<ApiKeyScope>,
}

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
