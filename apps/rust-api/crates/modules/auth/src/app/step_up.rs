//! The step-up mark of SEC-9: a verified email code marks the member as stepped up for
//! [`STEP_UP_TTL`]; money-moving operations of other modules read the mark through
//! [`StepUpProvider`] (adapted in `oxb_app`, ENG-583). The mark lives in the cache.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use oxb_infra_cache::Cache;
use oxb_kernel_core::{AppError, Clock};

/// How long a verified step-up code counts as fresh (SEC-9).
pub const STEP_UP_TTL: Duration = Duration::from_secs(5 * 60);

/// The cache key of a member's step-up mark; the value is the unix second it expires.
pub(crate) fn step_up_key(user_id: &str) -> String {
    format!("stepup:{user_id}")
}

/// Writes the mark of `user_id`, fresh until the returned time.
pub(crate) async fn mark(
    cache: &dyn Cache,
    clock: &dyn Clock,
    user_id: &str,
) -> Result<DateTime<Utc>, AppError> {
    let until = clock.now() + TimeDelta::from_std(STEP_UP_TTL).map_err(AppError::internal)?;
    cache
        .set(
            &step_up_key(user_id),
            until.timestamp().to_string().as_bytes(),
            STEP_UP_TTL,
        )
        .await
        .map_err(AppError::internal)?;
    Ok(until)
}

/// Reads the step-up mark of a member (SEC-9), without the rest of the auth module.
pub struct StepUpProvider {
    cache: Arc<dyn Cache>,
    clock: Arc<dyn Clock>,
}

impl StepUpProvider {
    /// The provider on the shared cache and clock.
    pub fn new(cache: Arc<dyn Cache>, clock: Arc<dyn Clock>) -> Self {
        Self { cache, clock }
    }

    /// Whether `user_id` verified a step-up code within the last [`STEP_UP_TTL`].
    ///
    /// # Errors
    /// A cache error.
    pub async fn is_fresh(&self, user_id: &str) -> Result<bool, AppError> {
        let Some(raw) = self
            .cache
            .get(&step_up_key(user_id))
            .await
            .map_err(AppError::internal)?
        else {
            return Ok(false);
        };
        let until = String::from_utf8_lossy(&raw).parse::<i64>().unwrap_or(0);
        Ok(until > self.clock.now().timestamp())
    }
}
