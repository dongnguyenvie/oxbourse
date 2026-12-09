//! The App Store side (SUB-7, SUB-10, SUB-13): verify a signed transaction, restore, and apply the
//! App Store Server Notifications v2.

use oxb_infra_storeverify::AppNotification;
use oxb_kernel_core::enums::{StoreTransactionStatus, SubscriptionStore};
use oxb_kernel_core::{AppError, codes, ids};

use super::{MySubscription, UseCases, store_err};
use crate::domain::constants::{HANDLED_APP_STORE_NOTIFICATIONS, RESTORE_MAX};
use crate::domain::{StoreNotification, errors};

/// The member a purchase's account token names: none is invalid, another member is a 409.
pub(crate) fn owned_by(token: &str, user_id: &str) -> Result<(), AppError> {
    if token.is_empty() {
        return Err(errors::invalid_purchase());
    }
    if !token.eq_ignore_ascii_case(user_id) {
        return Err(errors::purchase_belongs_to_another_account());
    }
    Ok(())
}

/// Verifies up to [`RESTORE_MAX`] items: a failure of one purchase is skipped unless the store is
/// down or the server failed; when none was restored the first failure is returned.
pub(crate) async fn restore_each<'a, F, Fut>(items: &'a [String], verify: F) -> Result<(), AppError>
where
    F: Fn(&'a str) -> Fut,
    Fut: Future<Output = Result<(), AppError>>,
{
    let mut first = None;
    let mut restored = 0;
    for item in items.iter().take(RESTORE_MAX) {
        match verify(item).await {
            Ok(()) => restored += 1,
            Err(e) => {
                if e.code() == codes::STORE_UNAVAILABLE || e.is_server_error() {
                    return Err(e);
                }
                first.get_or_insert(e);
            }
        }
    }
    match first {
        Some(e) if restored == 0 => Err(e),
        _ => Ok(()),
    }
}

impl UseCases {
    /// `verifyAppStorePurchase` (SUB-7).
    pub async fn verify_app_store_purchase(
        &self,
        user_id: &str,
        signed_transaction: &str,
    ) -> Result<MySubscription, AppError> {
        self.verify_app_store(user_id, signed_transaction).await?;
        self.my_subscription(user_id).await
    }

    pub(crate) async fn verify_app_store(
        &self,
        user_id: &str,
        signed: &str,
    ) -> Result<(), AppError> {
        let app = &self.stores.app_store;
        let t = app.verify_transaction(signed).await.map_err(store_err)?;
        owned_by(&t.app_account_token, user_id)?;
        let st = app.current_state(&t, "").await.map_err(store_err)?;
        self.apply(user_id, SubscriptionStore::AppStore, &st).await
    }

    /// `POST /v1/webhooks/app-store` (SUB-13): verified, recorded once, applied when its type
    /// changes a subscription.
    pub async fn handle_app_store_notification(
        &self,
        signed_payload: &str,
    ) -> Result<(), AppError> {
        let n = self
            .stores
            .app_store
            .verify_notification(signed_payload)
            .await
            .map_err(store_err)?;
        if n.notification_uuid.is_empty() || n.r#type.is_empty() {
            return Err(errors::invalid_purchase());
        }
        let now = self.clock.now();
        let mut row = StoreNotification {
            id: ids::new_string(),
            store: SubscriptionStore::AppStore.as_str().to_string(),
            notification_id: n.notification_uuid.clone(),
            r#type: n.r#type.clone(),
            subtype: (!n.subtype.is_empty()).then(|| n.subtype.clone()),
            payload: n.raw.clone(),
            received_at: now,
            processed_at: None,
            created_at: now,
        };
        if !self.claim_notification(&mut row).await? {
            return Ok(());
        }
        if HANDLED_APP_STORE_NOTIFICATIONS.contains(&n.r#type.as_str()) {
            self.apply_app_store_notification(&n).await?;
        }
        Ok(self
            .repo
            .mark_notification_processed(self.db.conn(), &row.id, self.clock.now())
            .await?)
    }

    async fn apply_app_store_notification(&self, n: &AppNotification) -> Result<(), AppError> {
        if n.signed_transaction_info.is_empty() {
            return Ok(());
        }
        let app = &self.stores.app_store;
        let t = app
            .verify_transaction(&n.signed_transaction_info)
            .await
            .map_err(store_err)?;
        let original = if t.original_transaction_id.is_empty() {
            t.transaction_id.clone()
        } else {
            t.original_transaction_id.clone()
        };
        if original.is_empty() {
            return Ok(());
        }
        let existing = self
            .repo
            .transaction_by_original(
                self.db.conn(),
                SubscriptionStore::AppStore.as_str(),
                &original,
            )
            .await?;
        let user_id = match existing {
            Some(e) => e.user_id,
            None => self.user_from_account_token(&t.app_account_token).await?,
        };
        if user_id.is_empty() {
            tracing::warn!(
                notification = %n.notification_uuid,
                transaction = %original,
                "subscriptions: notification for no member"
            );
            return Ok(());
        }
        let mut st = app
            .current_state(&t, &n.signed_renewal_info)
            .await
            .map_err(store_err)?;
        let now = self.clock.now();
        if n.r#type == "REFUND" || n.r#type == "REVOKE" {
            st.status = StoreTransactionStatus::Revoked;
            st.revoked_at.get_or_insert(now);
        } else if n.r#type == "DID_FAIL_TO_RENEW"
            && n.subtype != "GRACE_PERIOD"
            && st.status == StoreTransactionStatus::Active
            && st.expires_at <= now
        {
            st.status = StoreTransactionStatus::OnHold;
        }
        self.apply(&user_id, SubscriptionStore::AppStore, &st).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use oxb_kernel_core::codes;

    use super::restore_each;
    use crate::app::testing::*;
    use crate::domain::errors;

    #[tokio::test]
    async fn verify_app_store_purchase_cases() {
        let Some(h) = Harness::with_db() else { return };
        let (u, other) = (h.user(), h.user());
        // Forged JWS.
        let e = h
            .cases
            .verify_app_store_purchase(&u, "forged")
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::INVALID_PURCHASE));
        // No app account token.
        h.app_purchase("s0", h.subscription("o0", "bp_premium_1m", ""));
        let e = h
            .cases
            .verify_app_store_purchase(&u, "s0")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::INVALID_PURCHASE);
        // Another member's token.
        h.app_purchase("s1", h.subscription("o1", "bp_premium_1m", &other));
        let e = h
            .cases
            .verify_app_store_purchase(&u, "s1")
            .await
            .unwrap_err();
        assert_eq!(
            (e.status(), e.code()),
            (409, codes::PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT)
        );
        assert!(h.repo.state().txs.is_empty());
        // The token is the member id, case-insensitively; a valid one grants PREMIUM.
        h.app_purchase(
            "s2",
            h.subscription("o2", "bp_premium_1m", &u.to_uppercase()),
        );
        let s = h.cases.verify_app_store_purchase(&u, "s2").await.unwrap();
        assert_eq!(s.plan, "PREMIUM");
        assert_eq!(s.store.as_deref(), Some("APP_STORE"));
        assert_eq!(s.status.as_deref(), Some("ACTIVE"));
        // The store down is a 503.
        h.app.set_unavailable(true);
        let e = h
            .cases
            .verify_app_store_purchase(&u, "s2")
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (503, codes::STORE_UNAVAILABLE));
    }

    #[tokio::test]
    async fn app_store_notifications() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        h.app_purchase("s1", h.subscription("o1", "bp_premium_1m", &u));
        h.cases.verify_app_store_purchase(&u, "s1").await.unwrap();
        let status = |h: &Harness, o: &str| h.repo.tx_of("APP_STORE", o).unwrap().status;
        // Forged, or without a uuid or type: INVALID_PURCHASE.
        let e = h
            .cases
            .handle_app_store_notification("nope")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::INVALID_PURCHASE);
        h.app_notification("p-empty", "", "REFUND", "", "s1");
        let e = h
            .cases
            .handle_app_store_notification("p-empty")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::INVALID_PURCHASE);
        // A type that is not handled is recorded and processed, nothing applied.
        h.app_notification("p-price", "n-price", "PRICE_INCREASE", "", "s1");
        h.cases
            .handle_app_store_notification("p-price")
            .await
            .unwrap();
        assert_eq!(h.repo.state().notes.len(), 1);
        assert!(h.repo.state().notes[0].processed_at.is_some());
        assert_eq!(status(&h, "o1"), "ACTIVE");
        // REFUND revokes; a replay of the same uuid is a no-op.
        h.app_notification("p-refund", "n-refund", "REFUND", "", "s1");
        h.cases
            .handle_app_store_notification("p-refund")
            .await
            .unwrap();
        assert_eq!(status(&h, "o1"), "REVOKED");
        assert!(
            h.repo
                .tx_of("APP_STORE", "o1")
                .unwrap()
                .revoked_at
                .is_some()
        );
        h.repo.state().txs[0].status = "ACTIVE".into();
        h.cases
            .handle_app_store_notification("p-refund")
            .await
            .unwrap();
        assert_eq!(status(&h, "o1"), "ACTIVE");
        assert_eq!(h.repo.state().notes.len(), 2);
        // REVOKE too.
        h.app_notification("p-revoke", "n-revoke", "REVOKE", "", "s1");
        h.cases
            .handle_app_store_notification("p-revoke")
            .await
            .unwrap();
        assert_eq!(status(&h, "o1"), "REVOKED");
        // DID_FAIL_TO_RENEW past expiry: ON_HOLD, unless the subtype is GRACE_PERIOD.
        let mut late = h.subscription("o1", "bp_premium_1m", &u);
        late.expires_at = h.now() - chrono::Duration::hours(1);
        h.app.set_subscription(late);
        h.app_notification(
            "p-grace",
            "n-grace",
            "DID_FAIL_TO_RENEW",
            "GRACE_PERIOD",
            "s1",
        );
        h.cases
            .handle_app_store_notification("p-grace")
            .await
            .unwrap();
        assert_eq!(status(&h, "o1"), "ACTIVE");
        h.app_notification("p-fail", "n-fail", "DID_FAIL_TO_RENEW", "", "s1");
        h.cases
            .handle_app_store_notification("p-fail")
            .await
            .unwrap();
        assert_eq!(status(&h, "o1"), "ON_HOLD");
        // A notification for no member is recorded and skipped.
        h.app_purchase("s9", h.subscription("o9", "bp_premium_1m", &new_id()));
        h.app_notification("p-nobody", "n-nobody", "SUBSCRIBED", "", "s9");
        h.cases
            .handle_app_store_notification("p-nobody")
            .await
            .unwrap();
        assert!(h.repo.tx_of("APP_STORE", "o9").is_none());
        let notes = h.repo.state().notes.clone();
        let n = notes
            .iter()
            .find(|n| n.notification_id == "n-nobody")
            .unwrap();
        assert!(n.processed_at.is_some());
        // A member known by the account token only: SUBSCRIBED creates the purchase.
        let v = h.user();
        h.app_purchase("s8", h.subscription("o8", "bp_premium_1m", &v));
        h.app_notification("p-new", "n-new", "SUBSCRIBED", "", "s8");
        h.cases
            .handle_app_store_notification("p-new")
            .await
            .unwrap();
        assert_eq!(h.repo.tx_of("APP_STORE", "o8").unwrap().user_id, v);
    }

    #[tokio::test]
    async fn restore_each_rules() {
        let items: Vec<String> = (0..25).map(|i| i.to_string()).collect();
        // At most 20 are verified.
        let calls = AtomicUsize::new(0);
        restore_each(&items, |_| async {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 20);
        // 4xx failures are skipped; one restored is a success.
        let r = restore_each(&items[..3], |i| async move {
            if i == "1" {
                Ok(())
            } else {
                Err(errors::invalid_purchase())
            }
        })
        .await;
        assert!(r.is_ok());
        // None restored: the first failure.
        let e = restore_each(&items[..3], |i| async move {
            if i == "0" {
                Err(errors::purchase_belongs_to_another_account())
            } else {
                Err(errors::invalid_purchase())
            }
        })
        .await
        .unwrap_err();
        assert_eq!(e.code(), codes::PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT);
        // STORE_UNAVAILABLE stops at once, even after a restore.
        let calls = AtomicUsize::new(0);
        let e = restore_each(&items, |i| {
            calls.fetch_add(1, Ordering::SeqCst);
            async move {
                if i == "2" {
                    Err(errors::store_unavailable())
                } else {
                    Ok(())
                }
            }
        })
        .await
        .unwrap_err();
        assert_eq!(e.code(), codes::STORE_UNAVAILABLE);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        // So does a 5xx.
        let e = restore_each(&items, |_| async {
            Err(oxb_kernel_core::AppError::internal("boom"))
        })
        .await
        .unwrap_err();
        assert!(e.is_server_error());
        // Nothing to restore is fine.
        assert!(restore_each(&[], |_| async { Ok(()) }).await.is_ok());
    }
}
