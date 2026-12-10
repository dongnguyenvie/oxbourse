use std::time::Duration;

use oxb_infra_ratelimit::Rule;
use oxb_infra_security::sha256_hex;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::MemberStatus;
use oxb_kernel_db::Tx;
use oxb_mod_auth_port::{AuthPayload, ClientMeta, DeviceInput};
use oxb_mod_users_port::Restored;

use super::UseCases;
use crate::domain::jobs::purge_job_id;
use crate::domain::{account_banned, account_suspended, restore_unavailable};

/// The per-IP limit of `restoreAccount`: 10 per 10 minutes.
const RESTORE_RATE_LIMIT: u32 = 10;
const RESTORE_RATE_WINDOW: Duration = Duration::from_secs(10 * 60);

impl UseCases {
    /// Counts a `restoreAccount` call of the client address (`member.restoreAccount`, 10 per 10
    /// minutes): the wait before the next allowed call when refused. A limiter error lets the call
    /// through (fail open).
    pub async fn restore_retry_after(&self, ip: &str) -> Option<Duration> {
        let key = format!("rl:member.restoreAccount:ip:{}", sha256_hex(ip.as_bytes()));
        let rule = Rule {
            limit: RESTORE_RATE_LIMIT,
            window: RESTORE_RATE_WINDOW,
        };
        match self.limiter.allow(&key, rule).await {
            Ok(o) if !o.allowed => Some(o.retry_after),
            Ok(_) => None,
            Err(e) => {
                tracing::warn!(error = %e, "users: restore rate limit skipped");
                None
            }
        }
    }

    /// ACC-62: redeems the token of the `ACCOUNT_PENDING_DELETION` sign-in error, sets the status
    /// back (ACTIVE, or ONBOARDING if it never finished; a suspension comes back) and opens a
    /// session. `users.restored` is published in the same transaction (ENG-589).
    pub async fn restore_account(
        &self,
        token: &str,
        device: &DeviceInput,
        meta: &ClientMeta,
    ) -> Result<AuthPayload, AppError> {
        let accounts = &self.consumers.accounts;
        let Some(user_id) = accounts.redeem_restore_token(token).await? else {
            return Err(restore_unavailable());
        };
        let now = self.clock.now();
        let m = self.repo.find_user(self.db.conn(), &user_id).await?;
        let purge_after = match &m {
            Some(m)
                if m.status == MemberStatus::Deleted.as_str()
                    && m.purged_at.is_none()
                    && m.purge_after.is_some_and(|p| p > now) =>
            {
                m.purge_after
            }
            _ => None,
        };
        let (Some(m), Some(purge_after)) = (m, purge_after) else {
            return Err(restore_unavailable());
        };
        let mut status = if m.onboarding_completed_at.is_some() {
            MemberStatus::Active.as_str()
        } else {
            MemberStatus::Onboarding.as_str()
        };
        // A suspension or ban survives the deletion.
        if let Some(prev) = m.status_before_deletion.as_deref()
            && (prev == MemberStatus::Suspended.as_str() || prev == MemberStatus::Banned.as_str())
        {
            status = if prev == MemberStatus::Banned.as_str() {
                MemberStatus::Banned.as_str()
            } else {
                MemberStatus::Suspended.as_str()
            };
        }
        if status == MemberStatus::Banned.as_str() {
            return Err(account_banned());
        }
        let mut tx = self.db.begin().await?;
        self.restore_in(&mut tx, &user_id, status, now).await?;
        tx.commit().await?;
        if let Err(e) = self.jobs.cancel(&purge_job_id(&user_id, purge_after)).await {
            tracing::warn!(member_id = %user_id, error = %e, "users: purge job cancel failed");
        }
        tracing::info!(member_id = %user_id, "users: account restored");
        if status == MemberStatus::Suspended.as_str() && m.suspended_until.is_none_or(|u| u > now) {
            return Err(account_suspended(m.suspended_until));
        }
        accounts.start_session(&user_id, device, meta).await
    }

    async fn restore_in(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        status: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), AppError> {
        if !self.repo.restore(tx.conn(), user_id, status, now).await? {
            return Err(restore_unavailable());
        }
        self.publish_restored(
            tx,
            &Restored {
                user_id: user_id.to_owned(),
            },
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;

    #[tokio::test]
    async fn restore_rate_limit() {
        let h = Harness::new();
        for n in 1..=10 {
            assert!(
                h.cases.restore_retry_after("9.9.9.9").await.is_none(),
                "call {n}"
            );
        }
        let wait = h.cases.restore_retry_after("9.9.9.9").await;
        assert!(
            wait.is_some_and(|d| d <= std::time::Duration::from_secs(600)),
            "the 11th is refused"
        );
        assert!(
            h.cases.restore_retry_after("8.8.8.8").await.is_none(),
            "per address"
        );
    }
}
