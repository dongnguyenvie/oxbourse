//! Appeal tokens (MOD-81): random, single use, 30 minutes. The cache holds the claim under
//! `sanction-appeal:` + the SHA-256 hex of the token.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use oxb_infra_cache::Cache;
use oxb_infra_security::sha256_hex;
use oxb_kernel_core::AppError;
use serde::{Deserialize, Serialize};

use super::MemberInfo;
use crate::domain::{APPEAL_TOKEN_TTL, Action, UNAPPEALABLE_REASON};

/// What an appeal token stands for; the field names are those of the former Go API (a token it
/// issued still redeems).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Claim {
    #[serde(rename = "UserID")]
    pub user_id: String,
    #[serde(rename = "ActionID")]
    pub action_id: String,
}

fn token_key(token: &str) -> String {
    format!("sanction-appeal:{}", sha256_hex(token.as_bytes()))
}

/// Stores the claim under a random token; `None` when the cache is down (no form this time,
/// signing in again retries).
pub(super) async fn issue_token(cache: &dyn Cache, claim: &Claim) -> Option<String> {
    let mut buf = [0u8; 32];
    rand::fill(&mut buf[..]);
    let token = URL_SAFE_NO_PAD.encode(buf);
    let raw = serde_json::to_vec(claim).ok()?;
    match cache.set(&token_key(&token), &raw, APPEAL_TOKEN_TTL).await {
        Ok(()) => Some(token),
        Err(e) => {
            tracing::warn!(error = %e, "moderation: storing an appeal token failed");
            None
        }
    }
}

/// The claim of a token, which is burned; `None` for an unknown token.
pub(super) async fn redeem_token(
    cache: &dyn Cache,
    token: &str,
) -> Result<Option<Claim>, AppError> {
    let key = token_key(token);
    let Some(raw) = cache.get(&key).await.map_err(AppError::internal)? else {
        return Ok(None);
    };
    cache.delete(&[&key]).await.map_err(AppError::internal)?;
    Ok(serde_json::from_slice(&raw).ok())
}

/// The member is still under this kind of sanction (a suspension that ran out no longer is).
pub(super) fn still_applies(
    info: Option<&MemberInfo>,
    now: DateTime<Utc>,
    sanction_type: &str,
) -> bool {
    let want = match sanction_type {
        "BAN" => "BANNED",
        "SUSPEND" => "SUSPENDED",
        _ => return false,
    };
    let Some(st) = info else { return false };
    if st.status != want {
        return false;
    }
    want != "SUSPENDED" || st.suspended_until.is_none_or(|u| u > now)
}

/// A ban that cannot be appealed in the app (MOD-80, MOD-18).
pub(super) fn unappealable(a: &Action) -> bool {
    a.r#type == "BAN" && a.reason == UNAPPEALABLE_REASON
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use oxb_infra_cache::Cache;
    use oxb_infra_cache::memory::MemoryCache;

    use super::*;

    #[tokio::test]
    async fn token_single_use() {
        let cache = Arc::new(MemoryCache::new(100));
        let claim = Claim {
            user_id: "u1".into(),
            action_id: "a1".into(),
        };
        let token = issue_token(&*cache, &claim).await.unwrap();
        assert!(
            cache
                .get(&format!("sanction-appeal:{}", sha256_hex(token.as_bytes())))
                .await
                .unwrap()
                .is_some()
        );
        assert_eq!(redeem_token(&*cache, &token).await.unwrap(), Some(claim));
        assert_eq!(redeem_token(&*cache, &token).await.unwrap(), None);
        assert_eq!(redeem_token(&*cache, "unknown").await.unwrap(), None);
    }
}
