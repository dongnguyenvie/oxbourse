//! The check of a signed request (trading-api.md XAP-3, XAP-4, XAP-7), in the order of XAP-7: key,
//! allow-list, `recvWindow`, timestamp, signature, replay, rate limits, scope, consent.

use std::time::Duration;

use oxb_infra_ratelimit::Rule;
use oxb_infra_security::{equal_hex, hmac_sha256_hex};
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_core::span::record_member;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_http::MemberPrincipal;
use oxb_mod_apikeys_port::{ApiPrincipal, KeyRequest, RateClass, SignedRequest};

use super::{UseCases, cache, crypto, scopes_of};
use crate::domain::errors::{self, unauthenticated};
use crate::domain::{self, LAST_USED_EVERY};
use crate::infra::{self, KeyRow};

/// The calls a member, and an IP, may make in one window of each class (XAP-4): `order` per 2 s,
/// `other` per 1 s. The module takes them from `API_RATE_ORDER_LIMIT` / `API_RATE_OTHER_LIMIT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimits {
    pub order: u32,
    pub other: u32,
}

impl Default for RateLimits {
    /// Orders 100 per 2 s (50/s, burst 100), others 20 per 1 s.
    fn default() -> Self {
        Self {
            order: 100,
            other: 20,
        }
    }
}

impl RateLimits {
    /// The fixed-window rule of a class.
    pub fn rule(self, class: RateClass) -> Rule {
        match class {
            RateClass::Order => Rule {
                limit: self.order,
                window: Duration::from_secs(2),
            },
            RateClass::Other => Rule {
                limit: self.other,
                window: Duration::from_secs(1),
            },
        }
    }
}

fn class_name(class: RateClass) -> &'static str {
    match class {
        RateClass::Order => "order",
        RateClass::Other => "other",
    }
}

/// Whether `scopes` grant `need`: `TRADE` is needed for place and cancel, a read takes either.
pub fn grants(scopes: &[ApiKeyScope], need: ApiKeyScope) -> bool {
    match need {
        ApiKeyScope::Trade => scopes.contains(&ApiKeyScope::Trade),
        ApiKeyScope::Read => !scopes.is_empty(),
    }
}

impl UseCases {
    /// Verifies a signed request and counts it against the rate limits (XAP-4, XAP-7).
    ///
    /// # Errors
    /// 401 `API_KEY_INVALID`, 403 `IP_NOT_ALLOWED`, 400 `BAD_REQUEST`, 401
    /// `TIMESTAMP_OUT_OF_WINDOW`, 401 `SIGNATURE_INVALID`, 401 `SIGNATURE_REPLAY`, 429
    /// `RATE_LIMITED` with `Retry-After`, 403 `SCOPE_REQUIRED`, 403 `CONSENT_REQUIRED`, a database,
    /// cache or cipher error.
    pub async fn verify_signed(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError> {
        let row = self.key_row(&req.api_key, &req.client_ip).await?;
        let window = domain::recv_window(req.recv_window)?;
        let now = self.clock.now();
        domain::check_timestamp(now.timestamp_millis(), req.timestamp, window)?;

        let secret = self
            .cipher
            .decrypt(&row.secret_ciphertext)
            .map_err(crypto)?;
        let expected = hmac_sha256_hex(secret.as_bytes(), req.payload.as_bytes());
        let sent = req.signature.trim().to_ascii_lowercase();
        if !equal_hex(&expected, &sent) {
            return Err(unauthenticated(
                codes::SIGNATURE_INVALID,
                "the signature does not match",
            ));
        }

        // A signature is valid for at most recvWindow + the future skew: remember it that long.
        let ttl = Duration::from_millis(
            u64::try_from(window + domain::FUTURE_SKEW_MS).unwrap_or(u64::MAX),
        );
        let seen = self
            .cache
            .incr(&format!("apikeys:sig:{}:{sent}", row.id), ttl)
            .await
            .map_err(cache)?;
        if seen > 1 {
            return Err(unauthenticated(
                codes::SIGNATURE_REPLAY,
                "this signature was already used",
            ));
        }

        self.admit(row, &req.client_ip, req.class, req.scope, now)
            .await
    }

    /// Authenticates a request by its API key header alone, with no signature (XAP-35: the listen
    /// key calls of the compat user data stream), and counts it against the rate limits: key,
    /// allow-list, rate limits, scope, consent.
    ///
    /// # Errors
    /// 401 `API_KEY_INVALID`, 403 `IP_NOT_ALLOWED`, 429 `RATE_LIMITED` with `Retry-After`, 403
    /// `SCOPE_REQUIRED`, 403 `CONSENT_REQUIRED`, a database or cache error.
    pub async fn verify_key(&self, req: &KeyRequest) -> Result<ApiPrincipal, AppError> {
        let row = self.key_row(&req.api_key, &req.client_ip).await?;
        let now = self.clock.now();
        self.admit(row, &req.client_ip, req.class, req.scope, now)
            .await
    }

    /// The unrevoked key `api_key` of a member in good standing, its allow-list checked against `client_ip`.
    async fn key_row(&self, api_key: &str, client_ip: &str) -> Result<KeyRow, AppError> {
        let row = infra::by_api_key(self.db.conn(), api_key.trim())
            .await?
            .ok_or_else(|| unauthenticated(codes::API_KEY_INVALID, "unknown or revoked API key"))?;
        // ACC-72, XAP-7: a key of a banned, suspended or deleted member is as good as revoked.
        let status = self.members.status(self.db.conn(), row.member_id).await?;
        if status.is_none_or(|s| domain::member_refused(&s)) {
            return Err(unauthenticated(
                codes::API_KEY_INVALID,
                "the key's member may not trade",
            ));
        }
        if !domain::ip_allowed(&row.ip_allowlist, client_ip) {
            return Err(errors::ip_not_allowed());
        }
        Ok(row)
    }

    /// Counts one request of `class` against the member's limit (every key of the member and the
    /// member's bearer calls together) and the IP's (XAP-4).
    ///
    /// # Errors
    /// 429 `RATE_LIMITED` with `Retry-After`, or a cache error.
    pub async fn limit(
        &self,
        member_id: uuid::Uuid,
        client_ip: &str,
        class: RateClass,
    ) -> Result<(), AppError> {
        let rule = self.rate_limits.rule(class);
        let class = class_name(class);
        for key in [
            format!("apikeys:{class}:member:{member_id}"),
            format!("apikeys:{class}:ip:{client_ip}"),
        ] {
            let out = self.limiter.allow(&key, rule).await.map_err(cache)?;
            if !out.allowed {
                return Err(AppError::rate_limited_for(out.retry_after));
            }
        }
        Ok(())
    }

    /// The last checks of an authenticated key: the rate limits of `class` per member and per IP,
    /// then `scope`, then the member's consent (ACC-27, ACC-92); marks the key used.
    async fn admit(
        &self,
        row: KeyRow,
        client_ip: &str,
        class: RateClass,
        scope: ApiKeyScope,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<ApiPrincipal, AppError> {
        // OBS-1: the request is this member's from here on, a rate-limit refusal included.
        record_member(row.member_id);
        self.limit(row.member_id, client_ip, class).await?;

        let scopes = scopes_of(&row.scopes);
        if !grants(&scopes, scope) {
            return Err(errors::scope_required());
        }

        // The consent guard reads the member id only: a key has no session.
        self.guards
            .require_consent(&MemberPrincipal {
                user_id: row.member_id.to_string(),
                session_id: String::new(),
                status: String::new(),
            })
            .await?;

        self.mark_used(row.id, now).await;
        Ok(ApiPrincipal {
            key_id: row.id,
            member_id: row.member_id,
            scopes,
        })
    }

    /// Writes `lastUsedAt` at most once a minute per key; a failure only logs (XAP-7).
    async fn mark_used(&self, id: uuid::Uuid, now: chrono::DateTime<chrono::Utc>) {
        match self
            .cache
            .incr(&format!("apikeys:used:{id}"), LAST_USED_EVERY)
            .await
        {
            Ok(1) => {
                if let Err(e) = infra::touch(self.db.conn(), id, now).await {
                    tracing::warn!(error = %e, "apikeys: lastUsedAt not written");
                }
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "apikeys: lastUsedAt gate unavailable"),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: signed request checks in XAP-7 order, replay, limits, scope"]
    fn verify_signed_rules() {}
}
