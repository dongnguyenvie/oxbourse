//! The Google Play side (SUB-7, SUB-10, SUB-13): verify, bind and acknowledge a purchase, and apply
//! the Real-time Developer Notifications.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use oxb_infra_storeverify::Subscription;
use oxb_kernel_core::enums::{StoreTransactionStatus, SubscriptionStore};
use oxb_kernel_core::{AppError, ids};
use serde::Deserialize;
use serde_json::Value;

use super::app_store::owned_by;
use super::{MySubscription, UseCases, store_err};
use crate::domain::constants::{PLAY_REVOKED_TYPE, VOIDED_SUBSCRIPTION, play_notification_type};
use crate::domain::{StoreNotification, environment, errors, offer_type};

/// A Pub/Sub push message (the `message` of the envelope).
#[derive(Debug, Clone, Default)]
pub struct PlayPush {
    pub message_id: String,
    pub data: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SubscriptionNotification {
    #[serde(default)]
    notification_type: i64,
    #[serde(default)]
    purchase_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoidedPurchaseNotification {
    #[serde(default)]
    purchase_token: String,
    #[serde(default)]
    product_type: i64,
}

/// The decoded `data` of a push (DeveloperNotification).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeveloperNotification {
    #[serde(default)]
    package_name: String,
    subscription_notification: Option<SubscriptionNotification>,
    voided_purchase_notification: Option<VoidedPurchaseNotification>,
    test_notification: Option<Value>,
}

impl UseCases {
    /// Whether the push carries a Google-signed JWT for our endpoint.
    pub async fn verify_play_push(&self, authorization: &str) -> bool {
        self.stores.google_play.verify_push(authorization).await
    }

    /// `verifyPlayPurchase` (SUB-7).
    pub async fn verify_play_purchase(
        &self,
        user_id: &str,
        product_id: &str,
        purchase_token: &str,
    ) -> Result<MySubscription, AppError> {
        self.verify_play(user_id, product_id, purchase_token)
            .await?;
        self.my_subscription(user_id).await
    }

    /// `product_id` empty (restore) accepts any product.
    pub(crate) async fn verify_play(
        &self,
        user_id: &str,
        product_id: &str,
        token: &str,
    ) -> Result<(), AppError> {
        let st = self
            .stores
            .google_play
            .subscription(token)
            .await
            .map_err(store_err)?;
        if st.pending || (!product_id.is_empty() && st.product_id != product_id) {
            return Err(errors::invalid_purchase());
        }
        owned_by(&st.account_token, user_id)?;
        self.sync_play(user_id, &st).await
    }

    /// Applies a Play subscription, ends the purchase it replaces and acknowledges it.
    pub(crate) async fn sync_play(&self, user_id: &str, st: &Subscription) -> Result<(), AppError> {
        self.apply(user_id, SubscriptionStore::PlayStore, st)
            .await?;
        if !st.linked_purchase_token.is_empty() {
            self.end_linked(user_id, &st.linked_purchase_token).await?;
        }
        let grants = matches!(
            st.status,
            StoreTransactionStatus::Active | StoreTransactionStatus::Grace
        );
        if grants && !st.acknowledged {
            self.stores
                .google_play
                .acknowledge(&st.product_id, &st.original_transaction_id)
                .await
                .map_err(store_err)?;
        }
        Ok(())
    }

    async fn end_linked(&self, user_id: &str, linked_token: &str) -> Result<(), AppError> {
        let old = self
            .repo
            .transaction_by_original(
                self.db.conn(),
                SubscriptionStore::PlayStore.as_str(),
                linked_token,
            )
            .await?;
        let Some(old) = old.filter(|o| o.user_id == user_id) else {
            return Ok(());
        };
        let live = [
            StoreTransactionStatus::Active,
            StoreTransactionStatus::Grace,
            StoreTransactionStatus::OnHold,
        ];
        if !live.iter().any(|s| s.as_str() == old.status) {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        if let Err(e) = self
            .repo
            .end_transaction(tx.conn(), &old.id, self.clock.now())
            .await
        {
            let _ = tx.rollback().await;
            return Err(e.into());
        }
        tx.commit().await?;
        tracing::info!(transaction = %old.id, "subscriptions: linked purchase ended");
        self.ent.invalidate(user_id).await;
        Ok(())
    }

    /// `POST /v1/webhooks/google-play` (SUB-13): decoded, recorded once, applied when it is for
    /// our package. A notification that cannot be applied (4xx) is recorded and dropped; a 5xx is
    /// returned so Pub/Sub retries.
    pub async fn handle_play_push(&self, push: &PlayPush) -> Result<(), AppError> {
        if push.message_id.is_empty() || push.data.is_empty() {
            return Err(errors::invalid_purchase());
        }
        let raw = STANDARD
            .decode(push.data.as_bytes())
            .map_err(|_| errors::invalid_purchase())?;
        let ev: DeveloperNotification =
            serde_json::from_slice(&raw).map_err(|_| errors::invalid_purchase())?;
        let typ = match (
            &ev.subscription_notification,
            &ev.voided_purchase_notification,
        ) {
            (Some(sub), _) => play_notification_type(sub.notification_type),
            (None, Some(_)) => "VOIDED_PURCHASE".to_string(),
            _ if ev.test_notification.as_ref().is_some_and(|t| !t.is_null()) => "TEST".to_string(),
            _ => "OTHER".to_string(),
        };
        let now = self.clock.now();
        let mut row = StoreNotification {
            id: ids::new_string(),
            store: SubscriptionStore::PlayStore.as_str().to_string(),
            notification_id: push.message_id.clone(),
            r#type: typ.clone(),
            subtype: None,
            payload: serde_json::from_slice(&raw).unwrap_or(Value::Null),
            received_at: now,
            processed_at: None,
            created_at: now,
        };
        if !self.claim_notification(&mut row).await? {
            return Ok(());
        }
        let pkg = self.stores.google_play.package_name();
        if !ev.package_name.is_empty() && ev.package_name == pkg {
            let r = match (
                &ev.subscription_notification,
                &ev.voided_purchase_notification,
            ) {
                (Some(sub), _) if !sub.purchase_token.is_empty() => {
                    self.on_play_subscription(&sub.purchase_token, sub.notification_type)
                        .await
                }
                (None, Some(v))
                    if !v.purchase_token.is_empty() && v.product_type == VOIDED_SUBSCRIPTION =>
                {
                    self.on_play_voided(&v.purchase_token).await
                }
                _ => Ok(()),
            };
            if let Err(e) = r {
                if e.is_server_error() {
                    return Err(e);
                }
                tracing::warn!(
                    message = %push.message_id,
                    r#type = %typ,
                    code = e.code(),
                    "subscriptions: play notification dropped"
                );
            }
        } else if !ev.package_name.is_empty() {
            tracing::warn!(
                message = %push.message_id,
                package = %ev.package_name,
                "subscriptions: play notification for another package ignored"
            );
        }
        Ok(self
            .repo
            .mark_notification_processed(self.db.conn(), &row.id, self.clock.now())
            .await?)
    }

    async fn on_play_subscription(
        &self,
        token: &str,
        notification_type: i64,
    ) -> Result<(), AppError> {
        let existing = self
            .repo
            .transaction_by_original(self.db.conn(), SubscriptionStore::PlayStore.as_str(), token)
            .await?;
        let mut st = self
            .stores
            .google_play
            .subscription(token)
            .await
            .map_err(store_err)?;
        if st.pending {
            return Ok(());
        }
        let user_id = match existing {
            Some(e) => e.user_id,
            None => self.user_from_account_token(&st.account_token).await?,
        };
        if user_id.is_empty() {
            tracing::warn!(product = %st.product_id, "subscriptions: play notification for no member");
            return Ok(());
        }
        if notification_type == PLAY_REVOKED_TYPE {
            st.status = StoreTransactionStatus::Revoked;
            st.revoked_at = Some(self.clock.now());
            st.auto_renew = false;
        }
        self.sync_play(&user_id, &st).await
    }

    async fn on_play_voided(&self, token: &str) -> Result<(), AppError> {
        let Some(t) = self
            .repo
            .transaction_by_original(self.db.conn(), SubscriptionStore::PlayStore.as_str(), token)
            .await?
        else {
            return Ok(());
        };
        let st = Subscription {
            product_id: t.product_id.clone(),
            original_transaction_id: t.original_transaction_id.clone(),
            transaction_id: t.transaction_id.clone(),
            environment: environment(&t.environment),
            account_token: t.user_id.clone(),
            purchased_at: t.purchased_at,
            expires_at: t.expires_at,
            auto_renew: false,
            status: StoreTransactionStatus::Revoked,
            grace_expires_at: None,
            revoked_at: Some(t.revoked_at.unwrap_or_else(|| self.clock.now())),
            is_trial: t.is_trial,
            offer_type: t.offer_type.as_deref().and_then(offer_type),
            payload: t.payload.clone(),
            linked_purchase_token: String::new(),
            acknowledged: false,
            pending: false,
        };
        self.apply(&t.user_id, SubscriptionStore::PlayStore, &st)
            .await
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use oxb_kernel_core::codes;
    use serde_json::json;

    use super::PlayPush;
    use crate::app::testing::*;

    fn push(id: &str, body: serde_json::Value) -> PlayPush {
        PlayPush {
            message_id: id.into(),
            data: STANDARD.encode(body.to_string()),
        }
    }

    fn sub_note(token: &str, kind: i64) -> serde_json::Value {
        json!({
            "packageName": PACKAGE,
            "subscriptionNotification": {"notificationType": kind, "purchaseToken": token}
        })
    }

    #[tokio::test]
    async fn verify_play_purchase_cases() {
        let Some(h) = Harness::with_db() else { return };
        let (u, other) = (h.user(), h.user());
        // Unknown token.
        let e = h
            .cases
            .verify_play_purchase(&u, "bp_premium_1m", "x")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::INVALID_PURCHASE);
        // Pending, or another product.
        let mut pending = h.subscription("t1", "bp_premium_1m", &u);
        pending.pending = true;
        h.play_purchase(pending);
        let e = h
            .cases
            .verify_play_purchase(&u, "bp_premium_1m", "t1")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::INVALID_PURCHASE);
        h.play_purchase(h.subscription("t2", "bp_premium_6m", &u));
        let e = h
            .cases
            .verify_play_purchase(&u, "bp_premium_1m", "t2")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::INVALID_PURCHASE);
        // Another member's account id.
        h.play_purchase(h.subscription("t3", "bp_premium_1m", &other));
        let e = h
            .cases
            .verify_play_purchase(&u, "bp_premium_1m", "t3")
            .await
            .unwrap_err();
        assert_eq!(
            (e.status(), e.code()),
            (409, codes::PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT)
        );
        assert!(!h.play.is_acknowledged("bp_premium_1m", "t3"));
        // A valid one grants, ends the linked purchase and acknowledges.
        h.seed(
            &u,
            "PLAY_STORE",
            "old",
            "ACTIVE",
            h.now() + chrono::Duration::days(5),
        );
        let mut st = h.subscription("t4", "bp_premium_1m", &u);
        st.linked_purchase_token = "old".into();
        h.play_purchase(st);
        let s = h
            .cases
            .verify_play_purchase(&u, "bp_premium_1m", "t4")
            .await
            .unwrap();
        assert_eq!(
            (s.plan.as_str(), s.store.as_deref()),
            ("PREMIUM", Some("PLAY_STORE"))
        );
        assert!(h.play.is_acknowledged("bp_premium_1m", "t4"));
        assert_eq!(h.repo.tx_of("PLAY_STORE", "old").unwrap().status, "EXPIRED");
        assert_eq!(h.repo.tx_of("PLAY_STORE", "t4").unwrap().status, "ACTIVE");
        // A linked purchase of another member is left alone.
        h.seed(
            &other,
            "PLAY_STORE",
            "theirs",
            "ACTIVE",
            h.now() + chrono::Duration::days(5),
        );
        let mut st = h.subscription("t5", "bp_premium_1m", &u);
        st.linked_purchase_token = "theirs".into();
        h.play_purchase(st);
        h.cases
            .verify_play_purchase(&u, "bp_premium_1m", "t5")
            .await
            .unwrap();
        assert_eq!(
            h.repo.tx_of("PLAY_STORE", "theirs").unwrap().status,
            "ACTIVE"
        );
        // The store down.
        h.play.set_unavailable(true);
        let e = h
            .cases
            .verify_play_purchase(&u, "bp_premium_1m", "t4")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::STORE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn play_push_cases() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        // Empty, bad base64, bad JSON.
        for p in [
            PlayPush::default(),
            PlayPush {
                message_id: "m".into(),
                data: "%%%".into(),
            },
            PlayPush {
                message_id: "m".into(),
                data: STANDARD.encode("not json"),
            },
        ] {
            let e = h.cases.handle_play_push(&p).await.unwrap_err();
            assert_eq!(e.code(), codes::INVALID_PURCHASE);
        }
        assert!(h.repo.state().notes.is_empty());
        // A purchase notification for a member known by the account token creates it.
        h.play_purchase(h.subscription("t1", "bp_premium_1m", &u));
        h.cases
            .handle_play_push(&push("m1", sub_note("t1", 4)))
            .await
            .unwrap();
        assert_eq!(h.repo.tx_of("PLAY_STORE", "t1").unwrap().user_id, u);
        assert!(h.play.is_acknowledged("bp_premium_1m", "t1"));
        let notes = h.repo.state().notes.clone();
        assert_eq!(notes[0].r#type, "SUBSCRIPTION_PURCHASED");
        assert!(notes[0].processed_at.is_some());
        // A replayed message id is a no-op.
        h.repo.state().txs[0].status = "EXPIRED".into();
        h.cases
            .handle_play_push(&push("m1", sub_note("t1", 2)))
            .await
            .unwrap();
        assert_eq!(h.repo.tx_of("PLAY_STORE", "t1").unwrap().status, "EXPIRED");
        // SUBSCRIPTION_REVOKED revokes.
        h.cases
            .handle_play_push(&push("m2", sub_note("t1", 12)))
            .await
            .unwrap();
        let t = h.repo.tx_of("PLAY_STORE", "t1").unwrap();
        assert_eq!(t.status, "REVOKED");
        assert!(!t.auto_renew);
        // A voided subscription revokes the stored purchase; a voided one-time product is ignored.
        h.play_purchase(h.subscription("t2", "bp_premium_1m", &u));
        h.cases
            .handle_play_push(&push("m3", sub_note("t2", 4)))
            .await
            .unwrap();
        let voided = |token: &str, kind: i64| {
            json!({
                "packageName": PACKAGE,
                "voidedPurchaseNotification": {"purchaseToken": token, "productType": kind}
            })
        };
        h.cases
            .handle_play_push(&push("m4", voided("t2", 2)))
            .await
            .unwrap();
        assert_eq!(h.repo.tx_of("PLAY_STORE", "t2").unwrap().status, "ACTIVE");
        h.cases
            .handle_play_push(&push("m5", voided("t2", 1)))
            .await
            .unwrap();
        assert_eq!(h.repo.tx_of("PLAY_STORE", "t2").unwrap().status, "REVOKED");
        assert_eq!(
            h.repo
                .state()
                .notes
                .iter()
                .find(|n| n.notification_id == "m5")
                .unwrap()
                .r#type,
            "VOIDED_PURCHASE"
        );
        // Another package, a test notification and an empty one are recorded and ignored.
        h.play_purchase(h.subscription("t3", "bp_premium_1m", &u));
        let mut foreign = sub_note("t3", 4);
        foreign["packageName"] = json!("com.other");
        h.cases
            .handle_play_push(&push("m6", foreign))
            .await
            .unwrap();
        assert!(h.repo.tx_of("PLAY_STORE", "t3").is_none());
        h.cases
            .handle_play_push(&push(
                "m7",
                json!({"packageName": PACKAGE, "testNotification": {"version": "1.0"}}),
            ))
            .await
            .unwrap();
        h.cases
            .handle_play_push(&push("m8", json!({})))
            .await
            .unwrap();
        let notes = h.repo.state().notes.clone();
        for (id, kind) in [
            ("m6", "SUBSCRIPTION_PURCHASED"),
            ("m7", "TEST"),
            ("m8", "OTHER"),
        ] {
            let n = notes.iter().find(|n| n.notification_id == id).unwrap();
            assert_eq!(n.r#type, kind);
            assert!(n.processed_at.is_some());
        }
        // A 4xx apply is dropped (unknown product), the notification still processed.
        h.play_purchase(h.subscription("t4", "bp_premium_3m", &u));
        h.cases
            .handle_play_push(&push("m9", sub_note("t4", 4)))
            .await
            .unwrap();
        assert!(h.repo.tx_of("PLAY_STORE", "t4").is_none());
        let n = h
            .repo
            .state()
            .notes
            .iter()
            .find(|n| n.notification_id == "m9")
            .cloned()
            .unwrap();
        assert!(n.processed_at.is_some());
        // A 5xx is returned for Pub/Sub to retry.
        h.play_purchase(h.subscription("t5", "bp_premium_1m", &u));
        h.play.set_unavailable(true);
        let e = h
            .cases
            .handle_play_push(&push("m10", sub_note("t5", 4)))
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::STORE_UNAVAILABLE);
        let n = h
            .repo
            .state()
            .notes
            .iter()
            .find(|n| n.notification_id == "m10")
            .cloned()
            .unwrap();
        assert!(n.processed_at.is_none());
    }
}
