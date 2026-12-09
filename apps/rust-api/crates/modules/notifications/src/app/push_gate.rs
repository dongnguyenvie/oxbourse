//! The send-time checks of a push (NTF-2, NTF-4): both members pushable, no block between them, the
//! conversation still open and not on screen.

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::{MemberStatus, NotificationType};

use super::UseCases;
use super::ports::PushAccount;
use crate::domain::jobs::PushPayload;

/// What the text of an allowed push needs.
#[derive(Debug, Clone, Default)]
pub(super) struct PushContext {
    pub recipient_locale: String,
    pub actor_name: String,
}

fn pushable(a: Option<&PushAccount>) -> bool {
    let Some(a) = a else { return false };
    if a.purged {
        return false;
    }
    [
        MemberStatus::Active,
        MemberStatus::Paused,
        MemberStatus::Hidden,
    ]
    .iter()
    .any(|s| s.as_str() == a.status)
}

impl UseCases {
    /// The context of the push, or `None` when it must not go.
    pub(super) async fn allow_push(
        &self,
        j: &PushPayload,
    ) -> Result<Option<PushContext>, AppError> {
        let accounts = &self.consumers.accounts;
        let recipient = accounts.account(&j.recipient_id).await?;
        if !pushable(recipient.as_ref()) {
            return Ok(None);
        }
        let Some(recipient) = recipient else {
            return Ok(None);
        };
        let actor = if j.actor_id == j.recipient_id {
            recipient.clone()
        } else {
            match accounts.account(&j.actor_id).await? {
                Some(a) if pushable(Some(&a)) => a,
                _ => return Ok(None),
            }
        };
        let blocked = self
            .consumers
            .blocks
            .blocked_among(&j.recipient_id, std::slice::from_ref(&j.actor_id))
            .await?;
        if blocked.contains(&j.actor_id) {
            return Ok(None);
        }
        if !self.still_valid(j).await? {
            return Ok(None);
        }
        Ok(Some(PushContext {
            recipient_locale: recipient.locale,
            actor_name: actor.first_name.unwrap_or_default(),
        }))
    }

    async fn still_valid(&self, j: &PushPayload) -> Result<bool, AppError> {
        match j.kind {
            NotificationType::NewMessage => {
                let chats = &self.consumers.chats;
                if chats.conversation_open(&j.conversation_id).await? != Some(true) {
                    return Ok(false);
                }
                Ok(!chats.is_viewing(&j.recipient_id, &j.conversation_id).await)
            }
        }
    }

    /// The unread count; the badge fails open (no badge).
    pub(super) async fn badge(&self, user_id: &str) -> Option<u32> {
        let n = self.consumers.chats.unread_messages(user_id).await.ok()?;
        Some(u32::try_from(n.max(0)).unwrap_or(u32::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::{Harness, account};
    use oxb_kernel_core::ids;

    struct Rig {
        h: Harness,
        recipient: String,
        actor: String,
    }

    fn rig() -> Rig {
        let h = Harness::offline();
        let (recipient, actor) = (h.active("vi"), h.active("en"));
        Rig {
            h,
            recipient,
            actor,
        }
    }

    impl Rig {
        fn job(&self) -> PushPayload {
            PushPayload {
                kind: NotificationType::NewMessage,
                recipient_id: self.recipient.clone(),
                actor_id: self.actor.clone(),
                conversation_id: ids::new_string(),
                text: "hi".into(),
            }
        }

        async fn allowed(&self) -> bool {
            self.h
                .cases
                .allow_push(&self.job())
                .await
                .unwrap()
                .is_some()
        }

        fn set(&self, id: &str, f: impl FnOnce(&mut PushAccount)) {
            f(self.h.world.accounts.lock().unwrap().get_mut(id).unwrap());
        }
    }

    #[tokio::test]
    async fn allow_push_cases() {
        // the happy path carries the recipient's locale and the actor's first name
        let r = rig();
        let ctx = r.h.cases.allow_push(&r.job()).await.unwrap().unwrap();
        assert_eq!(ctx.recipient_locale, "vi");
        assert_eq!(ctx.actor_name, "Ann");

        // an actor without a first name reads as empty; a self-push uses the recipient's own
        r.set(&r.actor, |a| a.first_name = None);
        let ctx = r.h.cases.allow_push(&r.job()).await.unwrap().unwrap();
        assert_eq!(ctx.actor_name, "");
        let mut me = r.job();
        me.actor_id = r.recipient.clone();
        let ctx = r.h.cases.allow_push(&me).await.unwrap().unwrap();
        assert_eq!(ctx.actor_name, "Ann");

        // unknown, purged or suspended / banned / deleted members are skipped, either side
        let r = rig();
        let mut unknown = r.job();
        unknown.recipient_id = ids::new_string();
        assert!(r.h.cases.allow_push(&unknown).await.unwrap().is_none());
        let mut unknown = r.job();
        unknown.actor_id = ids::new_string();
        assert!(r.h.cases.allow_push(&unknown).await.unwrap().is_none());
        for id in [r.recipient.clone(), r.actor.clone()] {
            let r = rig();
            let id = if id == r.recipient {
                r.recipient.clone()
            } else {
                r.actor.clone()
            };
            r.set(&id, |a| a.purged = true);
            assert!(!r.allowed().await, "purged");
            for status in ["SUSPENDED", "BANNED", "DELETED", "ONBOARDING"] {
                let r = rig();
                let id = if id == r.recipient {
                    r.recipient.clone()
                } else {
                    r.actor.clone()
                };
                r.set(&id, |a| a.status = status.into());
                assert!(!r.allowed().await, "{status}");
            }
        }
        // paused and hidden members still get pushes
        for status in ["PAUSED", "HIDDEN"] {
            let r = rig();
            r.set(&r.recipient, |a| a.status = status.into());
            assert!(r.allowed().await, "{status}");
        }

        // a blocked actor
        let r = rig();
        r.h.world.blocked.lock().unwrap().insert(r.actor.clone());
        assert!(!r.allowed().await);

        // a closed or unknown conversation, a conversation the recipient is viewing
        let r = rig();
        *r.h.world.open.lock().unwrap() = Some(false);
        assert!(!r.allowed().await);
        *r.h.world.open.lock().unwrap() = None;
        assert!(!r.allowed().await);
        *r.h.world.open.lock().unwrap() = Some(true);
        *r.h.world.viewing.lock().unwrap() = true;
        assert!(!r.allowed().await);
        *r.h.world.viewing.lock().unwrap() = false;
        assert!(r.allowed().await);
        let _ = account("en");
    }

    #[tokio::test]
    async fn badge_is_the_unread_count_clamped_at_zero() {
        let r = rig();
        *r.h.world.unread.lock().unwrap() = 7;
        assert_eq!(r.h.cases.badge(&r.recipient).await, Some(7));
        *r.h.world.unread.lock().unwrap() = -3;
        assert_eq!(r.h.cases.badge(&r.recipient).await, Some(0));
    }
}
