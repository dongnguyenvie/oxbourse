//! `notificationPreferences` (NTF-13): the toggles, all on when never changed.

use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::Preferences;

impl UseCases {
    pub async fn notification_preferences(&self, user_id: &str) -> Result<Preferences, AppError> {
        Ok(self
            .repo
            .preferences(self.db.conn(), user_id)
            .await?
            .unwrap_or_else(|| Preferences::default_for(user_id)))
    }
}
