//! A device push token (table `push_tokens`).

use chrono::{DateTime, Utc};

/// One Expo token of one device of one member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushToken {
    pub id: String,
    pub user_id: String,
    pub device_id: String,
    pub token: String,
    /// A `DevicePlatform` string.
    pub platform: String,
    /// `en` or `vi`.
    pub locale: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub disabled_at: Option<DateTime<Utc>>,
}

/// Reports an Expo push token: `ExponentPushToken[...]` or `ExpoPushToken[...]` with a non-empty
/// inside free of `]`.
pub fn is_expo_token(t: &str) -> bool {
    let Some(rest) = t
        .strip_prefix("ExponentPushToken[")
        .or_else(|| t.strip_prefix("ExpoPushToken["))
    else {
        return false;
    };
    let Some(inner) = rest.strip_suffix(']') else {
        return false;
    };
    !inner.is_empty() && !inner.contains(']')
}

/// `vi` or `en`.
pub fn normalize_locale(l: &str) -> &'static str {
    if l == "vi" { "vi" } else { "en" }
}

#[cfg(test)]
mod tests {
    use super::is_expo_token;

    #[test]
    fn expo_token_shape() {
        assert!(is_expo_token("ExponentPushToken[abc]"));
        assert!(is_expo_token("ExpoPushToken[abc-123]"));
        assert!(!is_expo_token("ExpoPushToken[]"));
        assert!(!is_expo_token("ExpoPushToken[a]b]"));
        assert!(!is_expo_token("ExpoPushToken[abc"));
        assert!(!is_expo_token("expopushtoken[abc]"));
        assert!(!is_expo_token("FcmToken[abc]"));
        assert!(!is_expo_token(""));
    }
}
