//! The listeners of the module. Both are idempotent, so a redelivery is harmless.

use oxb_infra_queue::{JobError, JobResult};
use uuid::Uuid;

use super::UseCases;
use crate::infra;

fn member(user_id: &str) -> Option<Uuid> {
    user_id.parse().ok()
}

fn retry(e: oxb_kernel_db::DbError) -> JobError {
    JobError::retry(oxb_kernel_core::AppError::from(e).to_string())
}

impl UseCases {
    /// `users.deleted`: revokes every live key of the member (ENG-129).
    pub async fn on_user_deleted(&self, user_id: &str) -> JobResult {
        let Some(id) = member(user_id) else {
            return Ok(());
        };
        infra::revoke_all(self.db.conn(), id, self.clock.now())
            .await
            .map_err(retry)
    }

    /// `users.purged`: deletes every key of the member (ENG-129).
    pub async fn on_user_purged(&self, user_id: &str) -> JobResult {
        let Some(id) = member(user_id) else {
            return Ok(());
        };
        infra::delete_all(self.db.conn(), id).await.map_err(retry)
    }
}
