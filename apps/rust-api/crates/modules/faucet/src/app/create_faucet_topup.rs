//! `createFaucetTopup` (FCT-10): a member tops up their real funding wallet from `system:faucet`.

use oxb_infra_ratelimit::Rule;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FaucetGrantSource;
use oxb_kernel_money::Amount;

use super::issue::{IssueRequest, Issued};
use super::{UseCases, principal_uuid};
use crate::domain::{
    FAUCET_RATE_LIMIT, FAUCET_RATE_WINDOW, faucet_disabled, faucet_paused, rate_limited,
};

/// What `createFaucetTopup` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateFaucetTopupInput {
    /// The asset code (`USDT`).
    pub asset: String,
    /// Minor units of the asset, > 0.
    pub amount: Amount,
    /// The `Idempotency-Key` header (XAP-2).
    pub idempotency_key: String,
}

impl UseCases {
    /// Tops up the member (FCT-10), checks in the order of the spec: the flag, the pause switch,
    /// a repeat of the key, the asset, the rate limit, the caps; then one `faucet` entry and its
    /// grant row (FCT-11).
    pub async fn create_faucet_topup(
        &self,
        user_id: &str,
        input: CreateFaucetTopupInput,
    ) -> Result<Issued, AppError> {
        if !self.settings.enabled {
            return Err(faucet_disabled());
        }
        if self.repo.settings(self.db.conn()).await?.paused {
            return Err(faucet_paused());
        }
        let member = principal_uuid(user_id)?;
        let code = input.asset.trim();
        if let Some(done) = self
            .replay(
                FaucetGrantSource::Member,
                member,
                &input.idempotency_key,
                member,
                code,
                input.amount,
            )
            .await?
        {
            return Ok(done);
        }
        let (asset, caps) = self.issuable(code).await?;
        self.rate_limit(member).await?;
        self.issue(
            IssueRequest {
                member,
                asset,
                caps,
                amount: input.amount,
                source: FaucetGrantSource::Member,
                granted_by: None,
                key: input.idempotency_key,
            },
            None,
        )
        .await
    }

    /// Counts one top-up of the member (`FAUCET_RATE_LIMIT` per `FAUCET_RATE_WINDOW_S`, FCT-3);
    /// 429 `RATE_LIMITED` with `retryAfterSeconds` when refused. A limiter error lets the call
    /// through (fail open): the daily cap still bounds it.
    async fn rate_limit(&self, member: uuid::Uuid) -> Result<(), AppError> {
        let rule = Rule {
            limit: FAUCET_RATE_LIMIT,
            window: FAUCET_RATE_WINDOW,
        };
        match self
            .limiter
            .allow(&format!("rl:faucet.topup:member:{member}"), rule)
            .await
        {
            Ok(o) if !o.allowed => {
                let wait = if o.retry_after.is_zero() {
                    FAUCET_RATE_WINDOW
                } else {
                    o.retry_after
                };
                Err(rate_limited(wait))
            }
            Ok(_) => Ok(()),
            Err(e) => {
                tracing::warn!(error = %e, "faucet: rate limit unavailable");
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: createFaucetTopup flag, pause, replay, asset, rate limit and caps"]
    fn create_faucet_topup_rules() {}
}
