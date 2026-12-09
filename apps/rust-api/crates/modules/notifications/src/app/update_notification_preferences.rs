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

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use chrono::Duration;
    use oxb_kernel_core::ids;

    #[tokio::test]
    async fn update_preferences_repo() {
        let Some(h) = Harness::with_db() else { return };
        let u = ids::new_string();

        // a member who never changed them has every toggle on
        let p = h.cases.notification_preferences(&u).await.unwrap();
        assert!(p.new_message);
        assert!(p.updated_at.is_none());

        // an empty body inserts the row with the defaults and stamps updated_at
        let p = h
            .cases
            .update_notification_preferences(&u, None)
            .await
            .unwrap();
        assert_eq!((p.new_message, p.updated_at), (true, Some(h.now())));

        // a set toggle is stored; the second write updates the same row
        h.set_now(h.now() + Duration::minutes(5));
        let p = h
            .cases
            .update_notification_preferences(&u, Some(false))
            .await
            .unwrap();
        assert_eq!((p.new_message, p.updated_at), (false, Some(h.now())));
        assert!(p.created_at.is_some());

        // an empty body keeps the toggle and stamps updated_at again
        h.set_now(h.now() + Duration::minutes(5));
        let p = h
            .cases
            .update_notification_preferences(&u, None)
            .await
            .unwrap();
        assert_eq!((p.new_message, p.updated_at), (false, Some(h.now())));
        let p = h
            .cases
            .update_notification_preferences(&u, Some(true))
            .await
            .unwrap();
        assert!(p.new_message);
    }
}
