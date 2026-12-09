//! `acknowledgeModerationNotice` (MOD-20): idempotent; a notice that is not the caller's or not a
//! warning changes nothing.

use oxb_kernel_core::{AppError, ids};

use super::UseCases;

impl UseCases {
    /// Marks the notice acknowledged.
    pub async fn acknowledge_moderation_notice(
        &self,
        user_id: &str,
        id: &str,
    ) -> Result<(), AppError> {
        if !ids::valid(id) {
            return Ok(());
        }
        self.repo
            .acknowledge(self.db.conn(), user_id, id, self.clock.now())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::ModerationActionType as T;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn acknowledge_moderation_notice_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (me, other) = (h.user(), h.user());
        let warn = h.act(&me, T::Warn, None).await;
        let suspend = h.act(&me, T::Suspend, Some(2)).await;
        // Another member's acknowledgement changes nothing.
        h.cases
            .acknowledge_moderation_notice(&other, &warn.id)
            .await
            .unwrap();
        assert_eq!(h.cases.my_moderation_notices(&me).await.unwrap().len(), 1);
        // A malformed id is ignored, a non-WARN action stays as it is.
        h.cases
            .acknowledge_moderation_notice(&me, "not-an-id")
            .await
            .unwrap();
        h.cases
            .acknowledge_moderation_notice(&me, &suspend.id)
            .await
            .unwrap();
        let actions = h.cases.admin_moderation_actions(&me).await.unwrap();
        let s = actions.iter().find(|a| a.id == suspend.id).unwrap();
        assert!(s.acknowledged_at.is_none());
        // The owner acknowledges once; a second call keeps the first time.
        h.cases
            .acknowledge_moderation_notice(&me, &warn.id)
            .await
            .unwrap();
        let first = h
            .cases
            .admin_moderation_actions(&me)
            .await
            .unwrap()
            .into_iter()
            .find(|a| a.id == warn.id)
            .unwrap()
            .acknowledged_at;
        assert!(first.is_some());
        h.clock.advance(chrono::Duration::minutes(5));
        h.cases
            .acknowledge_moderation_notice(&me, &warn.id)
            .await
            .unwrap();
        let again = h
            .cases
            .admin_moderation_actions(&me)
            .await
            .unwrap()
            .into_iter()
            .find(|a| a.id == warn.id)
            .unwrap()
            .acknowledged_at;
        assert_eq!(first, again);
        assert!(h.cases.my_moderation_notices(&me).await.unwrap().is_empty());
    }
}
