//! `unregisterPushToken`: drops one token of the member.

use oxb_kernel_core::AppError;

use super::UseCases;

impl UseCases {
    pub async fn unregister_push_token(&self, user_id: &str, token: &str) -> Result<(), AppError> {
        self.repo
            .delete_token(self.db.conn(), user_id, token)
            .await?;
        Ok(())
    }
}
