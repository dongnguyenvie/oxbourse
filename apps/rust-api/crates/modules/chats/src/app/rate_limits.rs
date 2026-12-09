//! Rate limits (CHA-30, CHA-31, CHA-126). A limiter error lets the call
//! through (fail open).

use std::time::Duration;

use oxb_infra_ratelimit::Rule;
use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::errors;
use crate::domain::{
    CONVERSATIONS_PER_HOUR, MESSAGES_PER_CONVERSATION_MINUTE, MESSAGES_PER_DAY,
    MESSAGES_PER_MINUTE, PHOTOS_PER_HOUR,
};

const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

impl UseCases {
    async fn hit(&self, key: String, limit: u32, window: Duration) -> Result<(), AppError> {
        match self.limiter.allow(&key, Rule { limit, window }).await {
            Ok(o) if !o.allowed => Err(errors::rate_limited(o.retry_after)),
            Ok(_) => Ok(()),
            Err(e) => {
                tracing::warn!(error = %e, key, "chats: rate limit skipped");
                Ok(())
            }
        }
    }

    /// Counts a send against the per-minute, per-conversation and per-day windows, and a photo
    /// against its hourly one.
    pub(crate) async fn consume_message(
        &self,
        user_id: &str,
        conversation_id: &str,
        photo: bool,
    ) -> Result<(), AppError> {
        self.hit(
            format!("chats:rl:min:{user_id}"),
            MESSAGES_PER_MINUTE,
            MINUTE,
        )
        .await?;
        self.hit(
            format!("chats:rl:conv:{user_id}:{conversation_id}"),
            MESSAGES_PER_CONVERSATION_MINUTE,
            MINUTE,
        )
        .await?;
        self.hit(format!("chats:rl:day:{user_id}"), MESSAGES_PER_DAY, DAY)
            .await?;
        if photo {
            self.hit(format!("chats:rl:photo:{user_id}"), PHOTOS_PER_HOUR, HOUR)
                .await?;
        }
        Ok(())
    }

    /// Counts a `createConversation` call.
    pub(crate) async fn consume_conversation(&self, user_id: &str) -> Result<(), AppError> {
        self.hit(
            format!("chats:rl:open:{user_id}"),
            CONVERSATIONS_PER_HOUR,
            HOUR,
        )
        .await
    }
}
