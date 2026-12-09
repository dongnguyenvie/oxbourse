//! `unsubscribeMarketingEmail` and the one-click webhook (MKT-14..16): the signed token is the
//! authority, no session. A test-send token (no member) is accepted and changes nothing.
//!
//! Token: `base64url(userId).base64url(HMAC-SHA256(userId))`, unpadded, no expiry, signed with
//! `MARKETING_UNSUBSCRIBE_SECRET`: a link mailed earlier keeps verifying.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use oxb_infra_ratelimit::Rule;
use oxb_infra_security::sha256_hex;
use oxb_kernel_core::enums::MarketingConsentSource;
use oxb_kernel_core::{AppError, codes, ids};
use sha2::Sha256;

use super::UseCases;
use super::set_consent::Meta;

/// The longest token the operation accepts.
pub const TOKEN_MAX: usize = 200;

fn mac(key: &[u8], user_id: &str) -> Vec<u8> {
    // HMAC accepts a key of any length, so `new_from_slice` cannot fail.
    let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(key)
        .unwrap_or_else(|_| unreachable!("HMAC takes any key length"));
    m.update(user_id.as_bytes());
    m.finalize().into_bytes().to_vec()
}

/// The link token of a member.
pub fn sign_unsubscribe_token(key: &str, user_id: &str) -> String {
    format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(user_id.as_bytes()),
        URL_SAFE_NO_PAD.encode(mac(key.as_bytes(), user_id))
    )
}

/// The member id of a token, or `None` for anything not signed by us.
pub fn verify_unsubscribe_token(key: &str, token: &str) -> Option<String> {
    if token.is_empty() || token.len() > TOKEN_MAX {
        return None;
    }
    let (id_part, mac_part) = token.split_once('.')?;
    if id_part.is_empty() || mac_part.is_empty() {
        return None;
    }
    let raw = URL_SAFE_NO_PAD.decode(id_part).ok()?;
    let user_id = String::from_utf8(raw).ok()?;
    let want = URL_SAFE_NO_PAD.encode(mac(key.as_bytes(), &user_id));
    let ok = want.len() == mac_part.len()
        && want
            .bytes()
            .zip(mac_part.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    ok.then_some(user_id)
}

/// 400 `INVALID_UNSUBSCRIBE_TOKEN`.
pub fn invalid_unsubscribe_token() -> AppError {
    AppError::bad_request(codes::INVALID_UNSUBSCRIBE_TOKEN, "")
}

/// The per-IP limit of `unsubscribeMarketingEmail`: 30 per hour.
const UNSUBSCRIBE_RATE_LIMIT: u32 = 30;
const UNSUBSCRIBE_RATE_WINDOW: Duration = Duration::from_secs(60 * 60);

impl UseCases {
    /// Counts an `unsubscribeMarketingEmail` call of the client address: the wait before the next
    /// allowed call when refused. A limiter error lets the call through (fail open).
    pub async fn unsubscribe_retry_after(&self, ip: &str) -> Option<Duration> {
        let key = format!("rl:marketing.unsubscribe:ip:{}", sha256_hex(ip.as_bytes()));
        let rule = Rule {
            limit: UNSUBSCRIBE_RATE_LIMIT,
            window: UNSUBSCRIBE_RATE_WINDOW,
        };
        match self.limiter.allow(&key, rule).await {
            Ok(o) if !o.allowed => Some(o.retry_after),
            Ok(_) => None,
            Err(e) => {
                tracing::warn!(error = %e, "notifications: unsubscribe rate limit skipped");
                None
            }
        }
    }

    /// Opts the token's member out.
    pub async fn unsubscribe(
        &self,
        token: &str,
        source: MarketingConsentSource,
        meta: &Meta,
    ) -> Result<(), AppError> {
        let Some(user_id) = verify_unsubscribe_token(&self.marketing.unsubscribe_secret, token)
        else {
            return Err(invalid_unsubscribe_token());
        };
        if !ids::valid(&user_id) {
            return Ok(());
        }
        let found = self
            .consumers
            .members
            .mail_members(std::slice::from_ref(&user_id))
            .await?;
        if !found.contains_key(&user_id) {
            return Ok(());
        }
        self.set_marketing_consent(&user_id, false, source, meta)
            .await
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::{Harness, member};
    use oxb_kernel_testkit::fetch_i64;

    /// Signed with the algorithm of the former Go API's unsubscribe links (HMAC-SHA256 of the
    /// member id bytes, base64url without padding), key `GO_KEY`.
    const GO_KEY: &str = "unsub-secret-go-vector";
    const GO_USER: &str = "018f3b0e-7c1a-7b52-9d2e-4a1f6c3b8d90";
    const GO_TOKEN: &str = "MDE4ZjNiMGUtN2MxYS03YjUyLTlkMmUtNGExZjZjM2I4ZDkw.7NHxM4yzcYCipojWzL_l5wAfiKKVuRW3imXHlyzO1BQ";

    #[test]
    fn unsubscribe_go_vector() {
        // a token mailed earlier verifies here, and ours is the same string
        assert_eq!(
            verify_unsubscribe_token(GO_KEY, GO_TOKEN).as_deref(),
            Some(GO_USER)
        );
        assert_eq!(sign_unsubscribe_token(GO_KEY, GO_USER), GO_TOKEN);

        // another key, a tampered id or mac, an empty token and a long one are nobody's
        assert_eq!(verify_unsubscribe_token("other", GO_TOKEN), None);
        let (id, mac) = GO_TOKEN.split_once('.').unwrap();
        assert_eq!(
            verify_unsubscribe_token(GO_KEY, &format!("{id}.{mac}x")),
            None
        );
        assert_eq!(verify_unsubscribe_token(GO_KEY, &format!("{id}.")), None);
        assert_eq!(verify_unsubscribe_token(GO_KEY, "nodot"), None);
        assert_eq!(verify_unsubscribe_token(GO_KEY, ""), None);
        assert_eq!(
            verify_unsubscribe_token(GO_KEY, &"a".repeat(TOKEN_MAX + 1)),
            None
        );
    }

    #[tokio::test]
    async fn unsubscribe_use_case() {
        let Some(h) = Harness::with_db() else { return };
        let key = "unsub-secret-unit-tests";
        let meta = Meta::default();
        let src = MarketingConsentSource::UnsubscribeLink;

        // a bad token is 400 INVALID_UNSUBSCRIBE_TOKEN
        let e = h
            .cases
            .unsubscribe("bad.token", src, &meta)
            .await
            .unwrap_err();
        assert_eq!(
            (e.status(), e.code()),
            (400, codes::INVALID_UNSUBSCRIBE_TOKEN)
        );

        // a non-uuid member and an unknown member change nothing
        let odd = sign_unsubscribe_token(key, "not-a-uuid");
        h.cases.unsubscribe(&odd, src, &meta).await.unwrap();
        let ghost = ids::new_string();
        h.cases
            .unsubscribe(&sign_unsubscribe_token(key, &ghost), src, &meta)
            .await
            .unwrap();
        let events = |u: &str| {
            let db = h.db.clone();
            let u = u.to_owned();
            async move {
                fetch_i64(
                    &db,
                    "SELECT count(*) FROM marketing_consent_events WHERE user_id = $1::uuid",
                    &[u.as_str().into()],
                )
                .await
            }
        };
        assert_eq!(events(&ghost).await, 0);

        // a valid token opts the member out with source UNSUBSCRIBE_LINK
        let uid = ids::new_string();
        h.world
            .members
            .lock()
            .unwrap()
            .insert(uid.clone(), member(&uid, "u@x.dev", "en"));
        h.cases
            .set_marketing_consent(&uid, true, MarketingConsentSource::Settings, &meta)
            .await
            .unwrap();
        h.cases
            .unsubscribe(&sign_unsubscribe_token(key, &uid), src, &meta)
            .await
            .unwrap();
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert!(!c.opt_in);
        assert_eq!(c.source, Some(src));
    }
}
