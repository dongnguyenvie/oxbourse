use oxb_kernel_core::{AppError, ids};
use oxb_mod_chats_port::ConversationOpened;

use super::{ConversationView, UseCases};
use crate::domain::errors::{invalid_target, not_allowed, not_found};
use crate::domain::{is_open, ordered_pair};

impl UseCases {
    /// CHA-123..126: opens or returns the 1-1 conversation with a member.
    pub async fn create_conversation(
        &self,
        user_id: &str,
        member_id: &str,
    ) -> Result<ConversationView, AppError> {
        if member_id == user_id {
            return Err(invalid_target());
        }
        self.consume_conversation(user_id).await?;
        let pair = [user_id.to_owned(), member_id.to_owned()];
        let cards = self.consumers.members.chat_members(&pair).await?;
        let me_open = cards.get(user_id).is_some_and(|c| is_open(&c.status));
        let other_active = cards.get(member_id).is_some_and(|c| c.status == "ACTIVE");
        if !me_open || !other_active {
            return Err(not_found());
        }
        if !self.consumers.gate.can_message(user_id, member_id).await? {
            return Err(not_allowed());
        }
        let (low, high) = ordered_pair(user_id, member_id);
        let mut tx = self.db.begin().await?;
        let (id, created) = self
            .repo
            .open_for_pair(tx.conn(), &ids::new_string(), low, high, self.clock.now())
            .await?;
        if created {
            self.publish_conversation_opened(
                &mut tx,
                &ConversationOpened {
                    conversation_id: id.clone(),
                    opened_by: user_id.to_owned(),
                    member_id: member_id.to_owned(),
                },
            )
            .await?;
        }
        tx.commit().await?;
        self.open_view(user_id, &id).await?.ok_or_else(not_found)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_mod_chats_port::CONVERSATION_OPENED;

    #[tokio::test]
    async fn create_conversation_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b) = (h.user(), h.user());
        let code = |e: oxb_kernel_core::AppError| (e.status(), e.code());
        // oneself
        let e = h.cases.create_conversation(&a, &a).await.unwrap_err();
        assert_eq!(code(e), (400, "INVALID_TARGET"));
        // an inactive or unknown member, a paused or removed caller
        let paused = h.user_with("PAUSED");
        assert_eq!(
            h.cases
                .create_conversation(&a, &paused)
                .await
                .unwrap_err()
                .status(),
            404
        );
        assert_eq!(
            h.cases
                .create_conversation(&a, &h.user_with("DELETED"))
                .await
                .unwrap_err()
                .status(),
            404
        );
        assert_eq!(
            h.cases
                .create_conversation(&a, &uuid_like())
                .await
                .unwrap_err()
                .status(),
            404
        );
        assert_eq!(
            h.cases
                .create_conversation(&h.user_with("DELETED"), &b)
                .await
                .unwrap_err()
                .status(),
            404
        );
        assert!(
            h.cases.create_conversation(&paused, &b).await.is_ok(),
            "a paused caller may open"
        );
        assert!(h.events.topics().len() == 1);
        h.events.0.lock().unwrap().clear();
        // the gate
        *h.gate.0.lock().unwrap() = false;
        let e = h.cases.create_conversation(&a, &b).await.unwrap_err();
        assert_eq!(code(e), (403, "CHAT_NOT_ALLOWED"));
        *h.gate.0.lock().unwrap() = true;
        // opened once with one event, the existing pair is returned without another
        let v = h.cases.create_conversation(&a, &b).await.unwrap();
        assert_eq!(v.other_user_id, b);
        assert_eq!(h.events.topics(), vec![CONVERSATION_OPENED.to_owned()]);
        let again = h.cases.create_conversation(&b, &a).await.unwrap();
        assert_eq!(
            (again.id.as_str(), again.other_user_id.as_str()),
            (v.id.as_str(), a.as_str())
        );
        assert_eq!(h.events.topics().len(), 1);
    }

    fn uuid_like() -> String {
        oxb_kernel_core::ids::new_string()
    }
}
