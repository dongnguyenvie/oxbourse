//! Entities and rules of the apikeys module (no IO): the limits of XAP-6, the key material, the
//! allow-list and the clock window of XAP-7.

use std::fmt::Write as _;
use std::net::IpAddr;
use std::time::Duration;

use oxb_kernel_core::enums::MemberStatus;
use oxb_kernel_core::{AppError, codes};

/// Longest label after trimming (XAP-6, `packages/core` `API_KEY_LABEL`).
pub const LABEL_MAX: usize = 64;
/// Live keys per member (XAP-6, `API_KEY_MAX_PER_MEMBER`).
pub const MAX_PER_MEMBER: i64 = 20;
/// Addresses on one allow-list (XAP-6, `API_KEY_IP_ALLOWLIST_MAX`).
pub const IP_ALLOWLIST_MAX: usize = 20;
/// `recvWindow` when the request names none, ms (XAP-3, `API_KEY_RECV_WINDOW`).
pub const RECV_WINDOW_DEFAULT: i64 = 5_000;
/// Largest `recvWindow`, ms (XAP-7).
pub const RECV_WINDOW_MAX: i64 = 60_000;
/// How far ahead of the server a timestamp may be, ms (XAP-7).
pub const FUTURE_SKEW_MS: i64 = 1_000;
/// `lastUsedAt` is written at most once per this span per key (XAP-7).
pub const LAST_USED_EVERY: Duration = Duration::from_secs(60);
/// Prefix of the public key (XAP-6).
pub const API_KEY_PREFIX: &str = "oxb";

/// A fresh public key: `oxb` + 40 hex (20 random bytes).
pub fn new_api_key() -> String {
    format!("{API_KEY_PREFIX}{}", random_hex::<20>())
}

/// A fresh secret: 64 hex (32 random bytes).
pub fn new_secret() -> String {
    random_hex::<32>()
}

fn random_hex<const N: usize>() -> String {
    let mut bytes = [0u8; N];
    rand::fill(&mut bytes[..]);
    bytes.iter().fold(String::with_capacity(N * 2), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The label trimmed, 1..=64 characters.
pub fn label(raw: &str) -> Option<String> {
    let t = raw.trim();
    (1..=LABEL_MAX)
        .contains(&t.chars().count())
        .then(|| t.to_owned())
}

/// One allow-list address in canonical form (an IPv4-mapped IPv6 address as IPv4).
pub fn canonical_ip(raw: &str) -> Option<String> {
    raw.trim()
        .parse::<IpAddr>()
        .ok()
        .map(|ip| ip.to_canonical().to_string())
}

/// Whether `client` may use a key with this allow-list (an empty list allows every IP).
pub fn ip_allowed(allowlist: &[String], client: &str) -> bool {
    if allowlist.is_empty() {
        return true;
    }
    let Some(client) = canonical_ip(client) else {
        return false;
    };
    allowlist.contains(&client)
}

/// The `recvWindow` of a request: the default when absent, 400 outside 1..=60 000 (XAP-7).
pub fn recv_window(raw: Option<i64>) -> Result<i64, AppError> {
    let w = raw.unwrap_or(RECV_WINDOW_DEFAULT);
    if !(1..=RECV_WINDOW_MAX).contains(&w) {
        return Err(AppError::bad_request(
            codes::BAD_REQUEST,
            "recvWindow must be between 1 and 60000",
        ));
    }
    Ok(w)
}

/// The clock check of XAP-7: at most 1 s ahead of the server, at most `window` ms old.
pub fn check_timestamp(now_ms: i64, timestamp: i64, window: i64) -> Result<(), AppError> {
    if timestamp > now_ms.saturating_add(FUTURE_SKEW_MS)
        || now_ms.saturating_sub(timestamp) > window
    {
        return Err(AppError::new(
            401,
            codes::TIMESTAMP_OUT_OF_WINDOW,
            "the timestamp is outside recvWindow",
        ));
    }
    Ok(())
}

/// Whether a member of this status may not use API keys (ACC-72, XAP-7): the statuses the session
/// check refuses (ACC-36).
pub fn member_refused(status: &str) -> bool {
    [
        MemberStatus::Deleted,
        MemberStatus::Suspended,
        MemberStatus::Banned,
    ]
    .iter()
    .any(|s| s.as_str() == status)
}

#[cfg(test)]
mod tests {
    use super::member_refused;

    #[test]
    #[ignore = "test ticket: unit: label, allow-list, recvWindow and timestamp rules (XAP-6, XAP-7)"]
    fn rules() {}

    #[test]
    fn banned_suspended_deleted_members_are_refused() {
        for s in ["BANNED", "SUSPENDED", "DELETED"] {
            assert!(member_refused(s), "{s}");
        }
        for s in ["ACTIVE", "ONBOARDING", "PAUSED"] {
            assert!(!member_refused(s), "{s}");
        }
    }
}
