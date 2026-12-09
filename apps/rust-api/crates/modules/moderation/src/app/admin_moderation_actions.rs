//! `adminModerationActions` (MOD-16): a member's actions, newest first.

use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::{ACTIONS_SHOWN, Action};

impl UseCases {
    /// The member's last [`ACTIONS_SHOWN`] actions.
    pub async fn admin_moderation_actions(&self, user_id: &str) -> Result<Vec<Action>, AppError> {
        Ok(self
            .repo
            .actions_of(self.db.conn(), user_id, ACTIONS_SHOWN)
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::ModerationActionType as T;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn admin_moderation_actions_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (me, other) = (h.user(), h.user());
        h.act(&other, T::Warn, None).await;
        let mut made = Vec::new();
        for _ in 0..102 {
            h.clock.advance(chrono::Duration::seconds(1));
            made.push(h.act(&me, T::Warn, None).await.id);
        }
        let list = h.cases.admin_moderation_actions(&me).await.unwrap();
        assert_eq!(list.len(), 100);
        assert!(list.iter().all(|a| a.user_id == me));
        // Newest first.
        assert_eq!(list[0].id, made[101]);
        assert_eq!(list[99].id, made[2]);
        assert!(list.windows(2).all(|w| w[0].created_at >= w[1].created_at));
    }
}
