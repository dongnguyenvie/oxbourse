use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::TYPING_TTL;

/// The other member's typing state (CHA-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypingChange {
    pub conversation_id: String,
    pub user_id: String,
    pub is_typing: bool,
}

fn typing_key(conversation_id: &str, user_id: &str) -> String {
    format!("chats:typing:{conversation_id}:{user_id}")
}

impl UseCases {
    /// CHA-19: ephemeral, never stored in the database; it expires after 5 s without a refresh.
    /// Refreshes are throttled to one event per half TTL.
    pub async fn set_typing(
        &self,
        user_id: &str,
        conversation_id: &str,
        is_typing: bool,
    ) -> Result<(), AppError> {
        let a = self.access(conversation_id, user_id).await?;
        let key = typing_key(conversation_id, user_id);
        let now = self.clock.now().timestamp_millis();
        let change = TypingChange {
            conversation_id: conversation_id.to_owned(),
            user_id: user_id.to_owned(),
            is_typing,
        };
        if !is_typing {
            if let Err(e) = self.cache.delete(&[key.as_str()]).await {
                tracing::warn!(error = %e, "chats: typing state unavailable");
            }
            self.announcer.typing_changed(&a.other, &change).await;
            return Ok(());
        }
        // The key holds when the last typing event went out; refreshes within half the TTL only
        // extend it, so the other member still gets one event before their 5 s expiry.
        let mut last = 0_i64;
        if let Ok(Some(raw)) = self.cache.get(&key).await {
            last = String::from_utf8_lossy(&raw).parse().unwrap_or(0);
        }
        let half = (TYPING_TTL / 2).as_millis() as i64;
        let send_now = now - last >= half;
        if send_now {
            last = now;
        }
        if let Err(e) = self
            .cache
            .set(&key, last.to_string().as_bytes(), TYPING_TTL)
            .await
        {
            tracing::warn!(error = %e, "chats: typing state unavailable");
        }
        if send_now {
            self.announcer.typing_changed(&a.other, &change).await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, Pushed};
    use std::time::Duration;

    #[tokio::test]
    async fn set_typing_throttle() {
        let h = Harness::new();
        let (a, b, cid) = h.pair().await;
        let typing = |h: &Harness| {
            h.announcer
                .all()
                .into_iter()
                .filter(|p| matches!(p, Pushed::Typing(..)))
                .count()
        };
        h.cases.set_typing(&a, &cid, true).await.unwrap();
        assert_eq!(typing(&h), 1);
        match &h.announcer.all()[0] {
            Pushed::Typing(to, c) => assert_eq!((to, &c.user_id, c.is_typing), (&b, &a, true)),
            p => panic!("{p:?}"),
        }
        h.clock.advance(Duration::from_millis(1000));
        h.cases.set_typing(&a, &cid, true).await.unwrap();
        assert_eq!(typing(&h), 1, "inside half the TTL");
        h.clock.advance(Duration::from_millis(1600));
        h.cases.set_typing(&a, &cid, true).await.unwrap();
        assert_eq!(typing(&h), 2);
        h.cases.set_typing(&a, &cid, false).await.unwrap();
        assert_eq!(typing(&h), 3);
        h.cases.set_typing(&a, &cid, true).await.unwrap();
        assert_eq!(typing(&h), 4);
        assert_eq!(
            h.cases
                .set_typing(&h.user(), &cid, true)
                .await
                .unwrap_err()
                .status(),
            404
        );
        h.close(&cid);
        assert_eq!(
            h.cases
                .set_typing(&a, &cid, true)
                .await
                .unwrap_err()
                .status(),
            404
        );
    }
}
