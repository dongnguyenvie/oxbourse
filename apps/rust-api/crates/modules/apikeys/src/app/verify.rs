//! The check of a signed request (trading-api.md XAP-3, XAP-4, XAP-7), in the order of XAP-7: key,
//! allow-list, `recvWindow`, timestamp, signature, replay, rate limits, scope.

use std::time::Duration;

use oxb_infra_ratelimit::Rule;
use oxb_infra_security::{equal_hex, hmac_sha256_hex};
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_core::{AppError, codes};
use oxb_mod_apikeys_port::{ApiPrincipal, RateClass, SignedRequest};

use super::{UseCases, cache, crypto, scopes_of};
use crate::domain::{self, LAST_USED_EVERY};
use crate::infra;

/// The fixed-window rule of a class (XAP-4): orders 100 per 2 s (50/s, burst 100), others 20 per
/// 1 s.
pub fn rule(class: RateClass) -> Rule {
    match class {
        RateClass::Order => Rule {
            limit: 100,
            window: Duration::from_secs(2),
        },
        RateClass::Other => Rule {
            limit: 20,
            window: Duration::from_secs(1),
        },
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

fn unauthenticated(code: &'static str, message: &str) -> AppError {
    AppError::new(401, code, message)
}

impl UseCases {
    /// Verifies a signed request and counts it against the rate limits (XAP-4, XAP-7).
    ///
    /// # Errors
    /// 401 `API_KEY_INVALID`, 403 `IP_NOT_ALLOWED`, 400 `BAD_REQUEST`, 401
    /// `TIMESTAMP_OUT_OF_WINDOW`, 401 `SIGNATURE_INVALID`, 401 `SIGNATURE_REPLAY`, 429
    /// `RATE_LIMITED` with `Retry-After`, 403 `SCOPE_REQUIRED`, a database, cache or cipher error.
    pub async fn verify_signed(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError> {
        let row = infra::by_api_key(self.db.conn(), req.api_key.trim())
            .await?
            .ok_or_else(|| unauthenticated(codes::API_KEY_INVALID, "unknown or revoked API key"))?;
        if !domain::ip_allowed(&row.ip_allowlist, &req.client_ip) {
            return Err(AppError::forbidden(
                codes::IP_NOT_ALLOWED,
                "this IP is not on the key's allow-list",
            ));
        }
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

        let rule = rule(req.class);
        let class = class_name(req.class);
        for key in [
            format!("apikeys:{class}:member:{}", row.member_id),
            format!("apikeys:{class}:ip:{}", req.client_ip),
        ] {
            let out = self.limiter.allow(&key, rule).await.map_err(cache)?;
            if !out.allowed {
                return Err(AppError::rate_limited_for(out.retry_after));
            }
        }

        let scopes = scopes_of(&row.scopes);
        if !grants(&scopes, req.scope) {
            return Err(AppError::forbidden(
                codes::SCOPE_REQUIRED,
                "the API key lacks the scope of this operation",
            ));
        }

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
    #[ignore = "test ticket: unit: signed request checks in XAP-7 order, replay, limits, scope"]
    fn verify_signed_rules() {}
}
