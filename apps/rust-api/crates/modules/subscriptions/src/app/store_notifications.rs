//! Store notifications are claimed once (SUB-13), and bound to a member by the account token set at
//! purchase (SUB-9).

use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::ConstraintKind;

use super::UseCases;
use crate::domain::StoreNotification;

impl UseCases {
    /// Records `n` unless it was processed already. An unprocessed earlier delivery is reused
    /// (`n.id` takes its id), so a failed run is retried; a concurrent claim loses.
    pub(crate) async fn claim_notification(
        &self,
        n: &mut StoreNotification,
    ) -> Result<bool, AppError> {
        let existing = self
            .repo
            .notification(self.db.conn(), &n.store, &n.notification_id)
            .await?;
        if let Some(e) = existing {
            if e.processed_at.is_some() {
                return Ok(false);
            }
            n.id = e.id;
            return Ok(true);
        }
        match self.repo.create_notification(self.db.conn(), n).await {
            Ok(()) => Ok(true),
            Err(e) if e.constraint_kind() == Some(ConstraintKind::Unique) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    /// The member an account token names, empty when it is not a member id.
    pub(crate) async fn user_from_account_token(&self, token: &str) -> Result<String, AppError> {
        if !ids::valid(token) {
            return Ok(String::new());
        }
        let id = token.to_lowercase();
        if self.consumers.accounts.exists(&id).await? {
            Ok(id)
        } else {
            Ok(String::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;
    use crate::domain::StoreNotification;

    fn note(h: &Harness, id: &str) -> StoreNotification {
        StoreNotification {
            id: new_id(),
            store: "APP_STORE".into(),
            notification_id: id.into(),
            r#type: "SUBSCRIBED".into(),
            subtype: None,
            payload: serde_json::json!({}),
            received_at: h.now(),
            processed_at: None,
            created_at: h.now(),
        }
    }

    #[tokio::test]
    async fn claim_notification_cases() {
        let h = Harness::new();
        // A new one is claimed and stored.
        let mut n = note(&h, "n1");
        assert!(h.cases.claim_notification(&mut n).await.unwrap());
        assert_eq!(h.repo.state().notes.len(), 1);
        // Unprocessed: the earlier row is reused (the id is taken), claimed again.
        let first = n.id.clone();
        let mut again = note(&h, "n1");
        assert!(h.cases.claim_notification(&mut again).await.unwrap());
        assert_eq!(again.id, first);
        assert_eq!(h.repo.state().notes.len(), 1);
        // Processed: not claimed.
        h.repo.state().notes[0].processed_at = Some(h.now());
        let mut replay = note(&h, "n1");
        assert!(!h.cases.claim_notification(&mut replay).await.unwrap());
        // A concurrent insert loses.
        h.repo.state().notification_race = true;
        let mut raced = note(&h, "n2");
        assert!(!h.cases.claim_notification(&mut raced).await.unwrap());
    }

    #[tokio::test]
    async fn account_token_cases() {
        let h = Harness::new();
        let known = h.user();
        let unknown = new_id();
        for bad in ["", "not-a-uuid", unknown.as_str()] {
            assert_eq!(h.cases.user_from_account_token(bad).await.unwrap(), "");
        }
        assert_eq!(
            h.cases
                .user_from_account_token(&known.to_uppercase())
                .await
                .unwrap(),
            known
        );
        assert_eq!(
            h.cases.user_from_account_token(&known).await.unwrap(),
            known
        );
    }
}
