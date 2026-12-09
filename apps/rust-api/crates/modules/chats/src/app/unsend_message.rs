use chrono::Duration as ChronoDuration;
use oxb_kernel_core::{AppError, ids};

use super::{MessageView, UseCases};
use crate::domain::UNSEND_WINDOW;
use crate::domain::errors::{not_found, unsend_expired};

impl UseCases {
    /// CHA-90..92: unsends an own message within 15 minutes; unsending twice answers the same.
    pub async fn unsend_message(
        &self,
        user_id: &str,
        message_id: &str,
    ) -> Result<MessageView, AppError> {
        if !ids::valid(message_id) {
            return Err(not_found());
        }
        let m = self
            .repo
            .message(self.db.conn(), message_id)
            .await?
            .filter(|m| m.sender_id == user_id && m.deleted_at.is_none())
            .ok_or_else(not_found)?;
        let access = self.access(&m.conversation_id, user_id).await?;
        if m.unsent_at.is_some() {
            return Ok(self
                .message_view(&m, user_id, access.other_last_read.as_deref())
                .await);
        }
        let now = self.clock.now();
        let window = ChronoDuration::from_std(UNSEND_WINDOW).map_err(AppError::internal)?;
        if now - m.created_at > window {
            return Err(unsend_expired());
        }
        let unsent = self
            .repo
            .mark_unsent(self.db.conn(), &m.id, now)
            .await?
            .ok_or_else(not_found)?;
        let mine = self
            .message_view(&unsent, user_id, access.other_last_read.as_deref())
            .await;
        self.announcer.message_unsent(user_id, &mine).await;
        if unsent.photo_status.as_deref() != Some("PENDING") {
            let theirs = self.message_view(&unsent, &access.other, None).await;
            self.announcer.message_unsent(&access.other, &theirs).await;
        }
        Ok(mine)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, Pushed};
    use oxb_kernel_core::ids;
    use std::time::Duration;

    #[tokio::test]
    async fn unsend_message_rules() {
        let h = Harness::new();
        let (a, b, cid) = h.pair().await;
        let m = h.say(&cid, &a, "oops").await;
        for (uid, id) in [
            (b.clone(), m.id.clone()),
            (a.clone(), ids::new_string()),
            (a.clone(), "x".into()),
        ] {
            assert_eq!(
                h.cases
                    .unsend_message(&uid, &id)
                    .await
                    .unwrap_err()
                    .status(),
                404
            );
        }
        h.clock.advance(Duration::from_secs(14 * 60));
        let v = h.cases.unsend_message(&a, &m.id).await.unwrap();
        assert!(v.unsent_at.is_some() && v.text.is_none() && v.unsendable_until.is_none());
        let pushed = h.announcer.all();
        assert_eq!(pushed.len(), 2);
        assert!(matches!(&pushed[0], Pushed::Unsent(u, _) if *u == a));
        assert!(matches!(&pushed[1], Pushed::Unsent(u, _) if *u == b));
        h.announcer.clear();
        h.clock.advance(Duration::from_secs(3600));
        let again = h.cases.unsend_message(&a, &m.id).await.unwrap();
        assert_eq!(again.unsent_at, v.unsent_at);
        assert!(h.announcer.all().is_empty());
        let late = h.say(&cid, &a, "late").await;
        h.clock.advance(Duration::from_secs(15 * 60 + 1));
        let err = h.cases.unsend_message(&a, &late.id).await.unwrap_err();
        assert_eq!((err.status(), err.code()), (400, "UNSEND_EXPIRED"));
        let p = h.photo(&cid, &a, "PENDING").await;
        h.announcer.clear();
        h.cases.unsend_message(&a, &p.id).await.unwrap();
        let pushed = h.announcer.all();
        assert_eq!(pushed.len(), 1);
        assert!(matches!(&pushed[0], Pushed::Unsent(u, _) if *u == a));
    }
}
