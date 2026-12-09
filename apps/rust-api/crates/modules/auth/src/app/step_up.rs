//! The step-up mark of SEC-9: a verified step-up code marks the **session** that verified it as
//! stepped up for [`STEP_UP_TTL`]. Another session of the same member, a hijacked one included,
//! does not pass on it. Money-moving operations of other modules read the mark through
//! [`StepUpProvider`] (adapted in `oxb_app`, ENG-583); the operations guarded in the kernel read
//! it through [`StepUpGate`], bound into the shared guards. The mark lives in the cache.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use oxb_infra_cache::Cache;
use oxb_kernel_core::{AppError, Clock, codes};
use oxb_kernel_http::{MemberPrincipal, StepUpChecker, ValidateFuture};

/// How long a verified step-up code counts as fresh (SEC-9).
pub const STEP_UP_TTL: Duration = Duration::from_secs(5 * 60);

/// The cache key of a session's step-up mark; the value is `<user_id>:<unix second it expires>`.
pub(crate) fn step_up_key(session_id: &str) -> String {
    format!("stepup:{session_id}")
}

/// 403 `STEP_UP_REQUIRED` (SEC-9).
pub fn step_up_required() -> AppError {
    AppError::forbidden(codes::STEP_UP_REQUIRED, "confirm with an email code first")
}

/// Writes the mark of `session_id` of `user_id`, fresh until the returned time.
pub(crate) async fn mark(
    cache: &dyn Cache,
    clock: &dyn Clock,
    user_id: &str,
    session_id: &str,
) -> Result<DateTime<Utc>, AppError> {
    let until = clock.now() + TimeDelta::from_std(STEP_UP_TTL).map_err(AppError::internal)?;
    cache
        .set(
            &step_up_key(session_id),
            format!("{user_id}:{}", until.timestamp()).as_bytes(),
            STEP_UP_TTL,
        )
        .await
        .map_err(AppError::internal)?;
    Ok(until)
}

/// Reads the step-up mark of a session (SEC-9), without the rest of the auth module.
pub struct StepUpProvider {
    cache: Arc<dyn Cache>,
    clock: Arc<dyn Clock>,
}

impl StepUpProvider {
    /// The provider on the shared cache and clock.
    pub fn new(cache: Arc<dyn Cache>, clock: Arc<dyn Clock>) -> Self {
        Self { cache, clock }
    }

    /// Whether session `session_id` of `user_id` verified a step-up code within the last
    /// [`STEP_UP_TTL`].
    ///
    /// # Errors
    /// A cache error.
    pub async fn is_fresh(&self, user_id: &str, session_id: &str) -> Result<bool, AppError> {
        let Some(raw) = self
            .cache
            .get(&step_up_key(session_id))
            .await
            .map_err(AppError::internal)?
        else {
            return Ok(false);
        };
        let raw = String::from_utf8_lossy(&raw);
        let Some((owner, until)) = raw.rsplit_once(':') else {
            return Ok(false);
        };
        let until = until.parse::<i64>().unwrap_or(0);
        Ok(owner == user_id && until > self.clock.now().timestamp())
    }
}

/// The step-up check the auth module binds into the shared guards (SEC-9): the same mark as
/// [`StepUpProvider`].
pub struct StepUpGate(StepUpProvider);

impl StepUpGate {
    /// The gate on the shared cache and clock.
    pub fn new(cache: Arc<dyn Cache>, clock: Arc<dyn Clock>) -> Self {
        Self(StepUpProvider::new(cache, clock))
    }
}

impl StepUpChecker for StepUpGate {
    fn require_step_up<'a>(&'a self, member: &'a MemberPrincipal) -> ValidateFuture<'a, ()> {
        Box::pin(async move {
            if self.0.is_fresh(&member.user_id, &member.session_id).await? {
                Ok(())
            } else {
                Err(step_up_required())
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use oxb_infra_cache::Cache;
    use oxb_kernel_core::enums::Locale;
    use oxb_kernel_http::{MemberPrincipal, StepUpChecker};

    use super::{STEP_UP_TTL, StepUpGate, step_up_key};
    use crate::app::testing::{Harness, member};

    fn principal(user: &str, session: &str) -> MemberPrincipal {
        MemberPrincipal {
            user_id: user.into(),
            session_id: session.into(),
            status: "ACTIVE".into(),
        }
    }

    fn gate(h: &Harness) -> StepUpGate {
        StepUpGate::new(h.cache.clone(), h.clock.clone())
    }

    #[tokio::test]
    async fn step_up_rules() {
        let h = Harness::new();
        h.members
            .rows
            .lock()
            .unwrap()
            .push(member("u1", "a@x.io", "ACTIVE"));
        h.members
            .rows
            .lock()
            .unwrap()
            .push(member("u2", "b@x.io", "ACTIVE"));
        let c = &h.cases;
        let g = gate(&h);
        let me = principal("u1", "s1");
        // SEC-9: no mark yet
        assert_eq!(
            g.require_step_up(&me).await.unwrap_err().code(),
            "STEP_UP_REQUIRED"
        );
        let ch = c.request_step_up_otp("u1", Locale::En).await.unwrap();
        let code = h.mailed_code("a@x.io");
        // a step-up code never signs in nor confirms a contact change
        assert_eq!(
            c.verify_email_code(&ch.challenge_id, &code)
                .await
                .unwrap_err()
                .code(),
            "OTP_EXPIRED"
        );
        // another member cannot use my code, and it is burnt
        let other = principal("u2", "s2");
        assert!(
            c.verify_step_up_otp("u2", "s2", &ch.challenge_id, &code)
                .await
                .is_err()
        );
        assert!(g.require_step_up(&other).await.is_err());
        assert!(
            c.verify_step_up_otp("u1", "s1", &ch.challenge_id, &code)
                .await
                .is_err()
        );
        h.clear_cooldown("stepup:a@x.io").await;
        let ch = c.request_step_up_otp("u1", Locale::En).await.unwrap();
        let code = h.mailed_code("a@x.io");
        c.verify_step_up_otp("u1", "s1", &ch.challenge_id, &code)
            .await
            .unwrap();
        g.require_step_up(&me).await.unwrap();
        // the mark is bound to the session: another session of the same member is refused
        assert_eq!(
            g.require_step_up(&principal("u1", "s9"))
                .await
                .unwrap_err()
                .code(),
            "STEP_UP_REQUIRED"
        );
        // and to its member
        assert!(g.require_step_up(&principal("u2", "s1")).await.is_err());
        // and ends with its 5 minutes
        h.cache.delete(&[step_up_key("s1").as_str()]).await.unwrap();
        assert!(g.require_step_up(&me).await.is_err());
    }

    #[tokio::test]
    async fn a_step_up_mark_lives_five_minutes() {
        // SEC-9 (OXB-14.31): the mark ends 5 minutes after the code, never later.
        assert_eq!(STEP_UP_TTL.as_secs(), 300);
        let h = Harness::new();
        h.members
            .rows
            .lock()
            .unwrap()
            .push(member("u1", "a@x.io", "ACTIVE"));
        let c = &h.cases;
        let ch = c.request_step_up_otp("u1", Locale::En).await.unwrap();
        let code = h.mailed_code("a@x.io");
        let ends = c
            .verify_step_up_otp("u1", "s1", &ch.challenge_id, &code)
            .await
            .unwrap();
        assert_eq!(
            ends - *h.clock.0.lock().unwrap(),
            chrono::TimeDelta::minutes(5)
        );
        gate(&h)
            .require_step_up(&principal("u1", "s1"))
            .await
            .unwrap();
        // the clock past the 5 minutes: no longer fresh even while the cache entry lingers
        *h.clock.0.lock().unwrap() += chrono::TimeDelta::minutes(5);
        assert!(
            gate(&h)
                .require_step_up(&principal("u1", "s1"))
                .await
                .is_err()
        );
    }
}
