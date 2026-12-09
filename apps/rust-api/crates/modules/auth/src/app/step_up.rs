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
