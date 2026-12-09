//! The listeners of the module. Deletes are idempotent, so a redelivery is harmless.

use oxb_infra_queue::JobResult;

use super::{UseCases, retry};

impl UseCases {
    /// `auth.signedOut`: drops the tokens of that device (all of them when no device is named).
    pub async fn on_signed_out(&self, user_id: &str, device_id: &str) -> JobResult {
        let device = (!device_id.is_empty()).then_some(device_id);
        self.repo
            .delete_tokens(self.db.conn(), user_id, device)
            .await
            .map_err(retry)
    }

    /// `auth.signedOutEverywhere`, `users.deleted`: drops every token of the member.
    pub async fn on_user_gone(&self, user_id: &str) -> JobResult {
        self.repo
            .delete_tokens(self.db.conn(), user_id, None)
            .await
            .map_err(retry)
    }

    /// `users.purged`: drops the tokens, the toggles and the marketing rows (MKT-6).
    pub async fn on_user_purged(&self, user_id: &str) -> JobResult {
        self.on_user_gone(user_id).await?;
        self.consents
            .delete_user_marketing(self.db.conn(), user_id)
            .await
            .map_err(retry)?;
        self.repo
            .delete_preferences(self.db.conn(), user_id)
            .await
            .map_err(retry)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, expo, tw};
    use oxb_kernel_core::enums::MarketingConsentSource;
    use oxb_kernel_core::ids;

    async fn live(h: &Harness, uid: &str) -> usize {
        h.cases
            .repo
            .active_tokens(h.db.conn(), uid)
            .await
            .unwrap()
            .len()
    }

    async fn two_devices(h: &Harness) -> String {
        let uid = ids::new_string();
        for dev in ["d1", "d2"] {
            h.cases
                .repo
                .upsert_token(h.db.conn(), &tw(&uid, dev, &expo(), h.now()))
                .await
                .unwrap();
        }
        uid
    }

    #[tokio::test]
    async fn listeners_delete() {
        let Some(h) = Harness::with_db() else { return };

        // signedOut drops one device's tokens; a redelivery is a no-op
        let uid = two_devices(&h).await;
        h.cases.on_signed_out(&uid, "d1").await.unwrap();
        assert_eq!(live(&h, &uid).await, 1);
        h.cases.on_signed_out(&uid, "d1").await.unwrap();
        assert_eq!(live(&h, &uid).await, 1);

        // signedOutEverywhere (no device) and users.deleted drop all of them
        h.cases.on_signed_out(&uid, "").await.unwrap();
        assert_eq!(live(&h, &uid).await, 0);
        let uid = two_devices(&h).await;
        h.cases.on_user_gone(&uid).await.unwrap();
        assert_eq!(live(&h, &uid).await, 0);
        h.cases.on_user_gone(&uid).await.unwrap();

        // users.purged also drops preferences and the marketing consent
        let uid = two_devices(&h).await;
        h.cases
            .repo
            .save_preferences(h.db.conn(), &uid, Some(false), h.now())
            .await
            .unwrap();
        h.cases
            .set_marketing_consent(
                &uid,
                true,
                MarketingConsentSource::Settings,
                &Default::default(),
            )
            .await
            .unwrap();
        h.cases.on_user_purged(&uid).await.unwrap();
        assert_eq!(live(&h, &uid).await, 0);
        assert!(
            h.cases
                .repo
                .preferences(h.db.conn(), &uid)
                .await
                .unwrap()
                .is_none()
        );
        assert!(!h.cases.marketing_consent(&uid).await.unwrap().opt_in);
        assert!(
            h.cases
                .marketing_consent(&uid)
                .await
                .unwrap()
                .changed_at
                .is_none()
        );
        h.cases.on_user_purged(&uid).await.unwrap();
    }
}
