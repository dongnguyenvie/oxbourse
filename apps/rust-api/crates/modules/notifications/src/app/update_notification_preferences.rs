//! `updateNotificationPreferences` (NTF-13): changes the toggles that are set and returns them all.

use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::Preferences;

impl UseCases {
    pub async fn update_notification_preferences(
        &self,
        user_id: &str,
        new_message: Option<bool>,
    ) -> Result<Preferences, AppError> {
        self.repo
            .save_preferences(self.db.conn(), user_id, new_message, self.clock.now())
            .await?;
        self.notification_preferences(user_id).await
    }
}
