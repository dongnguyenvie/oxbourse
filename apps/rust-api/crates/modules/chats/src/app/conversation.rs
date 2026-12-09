use oxb_kernel_core::AppError;

use super::{ConversationView, UseCases};
use crate::domain::errors::not_found;

impl UseCases {
    /// One open conversation; `NOT_FOUND` when closed, foreign or blocked (CHA-29).
    pub async fn conversation(
        &self,
        user_id: &str,
        conversation_id: &str,
    ) -> Result<ConversationView, AppError> {
        self.open_view(user_id, conversation_id)
            .await?
            .ok_or_else(not_found)
    }

    /// The view of a conversation of the caller, none when it is closed or the other is out.
    pub(crate) async fn open_view(
        &self,
        user_id: &str,
        conversation_id: &str,
    ) -> Result<Option<ConversationView>, AppError> {
        if !oxb_kernel_core::ids::valid(conversation_id) {
            return Ok(None);
        }
        let Some(row) = self
            .repo
            .conversation(self.db.conn(), conversation_id)
            .await?
        else {
            return Ok(None);
        };
        let c = &row.conversation;
        if c.closed_at.is_some() || (c.user_low_id != user_id && c.user_high_id != user_id) {
            return Ok(None);
        }
        Ok(self
            .conversation_views(user_id, std::slice::from_ref(&row))
            .await?
            .into_iter()
            .next())
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_kernel_core::ids;

    #[tokio::test]
    async fn conversation_rules() {
        let h = Harness::new();
        let (a, b, cid) = h.pair().await;
        let v = h.cases.conversation(&a, &cid).await.unwrap();
        assert_eq!(
            (v.id.as_str(), v.other_user_id.as_str()),
            (cid.as_str(), b.as_str())
        );
        for (uid, id) in [
            (a.clone(), "nope".to_owned()),
            (a.clone(), ids::new_string()),
            (h.user(), cid.clone()),
        ] {
            assert_eq!(
                h.cases.conversation(&uid, &id).await.unwrap_err().status(),
                404
            );
        }
        h.block(&b);
        assert_eq!(
            h.cases.conversation(&a, &cid).await.unwrap_err().status(),
            404
        );
        h.blocks.0.lock().unwrap().clear();
        h.set_status(&b, "DELETED");
        assert_eq!(
            h.cases.conversation(&a, &cid).await.unwrap_err().status(),
            404
        );
        h.set_status(&b, "PAUSED");
        assert!(
            h.cases.conversation(&a, &cid).await.is_ok(),
            "PAUSED is open"
        );
        h.close(&cid);
        assert_eq!(
            h.cases.conversation(&a, &cid).await.unwrap_err().status(),
            404
        );
    }
}
