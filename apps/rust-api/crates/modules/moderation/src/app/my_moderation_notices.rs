//! `myModerationNotices` (MOD-20): the member's unacknowledged warnings.

use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::Action;

impl UseCases {
    /// The WARN actions the member has not acknowledged, oldest first.
    pub async fn my_moderation_notices(&self, user_id: &str) -> Result<Vec<Action>, AppError> {
        Ok(self.repo.notices(self.db.conn(), user_id).await?)
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::ModerationActionType as T;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn my_moderation_notices_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (me, other) = (h.user(), h.user());
        let first = h.act(&me, T::Warn, None).await;
        h.clock.advance(chrono::Duration::minutes(1));
        let second = h.act(&me, T::Warn, None).await;
        h.act(&me, T::Suspend, Some(3)).await;
        h.act(&other, T::Warn, None).await;
        let notices = h.cases.my_moderation_notices(&me).await.unwrap();
        let ids: Vec<_> = notices.iter().map(|a| a.id.clone()).collect();
        assert_eq!(ids, vec![first.id.clone(), second.id.clone()]);
        assert!(notices.iter().all(|a| a.r#type == "WARN"));
        h.cases
            .acknowledge_moderation_notice(&me, &first.id)
            .await
            .unwrap();
        let notices = h.cases.my_moderation_notices(&me).await.unwrap();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].id, second.id);
    }
}
