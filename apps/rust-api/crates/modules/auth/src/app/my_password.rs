//! `myPassword` (ACC-201): whether the signed-in member has a password, for Settings.

use oxb_kernel_core::AppError;

use super::UseCases;

impl UseCases {
    /// `true` when the member has set a password.
    pub async fn my_password(&self, user_id: &str) -> Result<bool, AppError> {
        Ok(self
            .repo
            .find_password_hash(self.db.conn(), user_id)
            .await?
            .is_some())
    }
}

// Tested with `setPassword` (set_password.rs).
