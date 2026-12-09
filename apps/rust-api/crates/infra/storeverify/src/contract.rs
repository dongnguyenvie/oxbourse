//! Shared driver suite (feature `contract`): every driver of `oxb_infra_storeverify` runs the same
//! cases. A driver test builds the driver with what the store knows (the `fake` driver in
//! this module's tests; `appstore` and `googleplay` with recorded payloads in their own) and calls
//! each case; a case returns `Err` with what differs.

use oxb_kernel_core::enums::StoreEnvironment;

use crate::{AppStore, GooglePlay, StoreError};

type Outcome = std::result::Result<(), String>;

fn expect<T: std::fmt::Debug>(case: &str, got: crate::Result<T>, want: StoreError) -> Outcome {
    match got {
        Err(e) if e == want => Ok(()),
        other => Err(format!("{case}: want {want:?}, got {other:?}")),
    }
}

/// A payload that is not a signed JWS of the store is Invalid (or Unavailable without
/// configuration, never accepted).
pub async fn app_store_rejects_garbage(store: &dyn AppStore) -> Outcome {
    for case in ["", "not-a-jws", "a.b.c"] {
        match store.verify_transaction(case).await {
            Err(_) => {}
            Ok(t) => return Err(format!("verify_transaction({case:?}) accepted {t:?}")),
        }
        if let Ok(n) = store.verify_notification(case).await {
            return Err(format!("verify_notification({case:?}) accepted {n:?}"));
        }
    }
    Ok(())
}

/// An original transaction id the store does not know is Invalid.
pub async fn app_store_unknown_lookup_is_invalid(store: &dyn AppStore, unknown: &str) -> Outcome {
    expect(
        "lookup(unknown)",
        store.lookup(unknown, StoreEnvironment::Sandbox).await,
        StoreError::Invalid,
    )
}

/// `signed` verifies, and `lookup` of its original transaction returns the same product and ids.
pub async fn app_store_verified_then_looked_up(store: &dyn AppStore, signed: &str) -> Outcome {
    let t = store
        .verify_transaction(signed)
        .await
        .map_err(|e| format!("verify_transaction: {e}"))?;
    let original = if t.original_transaction_id.is_empty() {
        t.transaction_id.clone()
    } else {
        t.original_transaction_id.clone()
    };
    let s = store
        .lookup(&original, t.environment)
        .await
        .map_err(|e| format!("lookup: {e}"))?;
    if s.original_transaction_id != original || s.product_id != t.product_id {
        return Err(format!("lookup returned {s:?} for {t:?}"));
    }
    Ok(())
}

/// A push without a valid bearer token is refused.
pub async fn google_play_rejects_bad_push(store: &dyn GooglePlay) -> Outcome {
    for auth in ["", "Bearer", "Basic abc", "Bearer not-a-token"] {
        if store.verify_push(auth).await {
            return Err(format!("verify_push({auth:?}) accepted"));
        }
    }
    Ok(())
}

/// A purchase token Play does not know is Invalid for every call.
pub async fn google_play_unknown_token_is_invalid(
    store: &dyn GooglePlay,
    unknown: &str,
) -> Outcome {
    expect(
        "subscription(unknown)",
        store.subscription(unknown).await,
        StoreError::Invalid,
    )?;
    expect(
        "product(unknown)",
        store.product("product", unknown).await,
        StoreError::Invalid,
    )?;
    expect(
        "acknowledge(unknown)",
        store.acknowledge("product", unknown).await,
        StoreError::Invalid,
    )
}

/// A known subscription token comes back with itself as the original transaction id.
pub async fn google_play_subscription_keeps_token(store: &dyn GooglePlay, token: &str) -> Outcome {
    let s = store
        .subscription(token)
        .await
        .map_err(|e| format!("subscription: {e}"))?;
    if s.original_transaction_id != token {
        return Err(format!(
            "original_transaction_id {:?}",
            s.original_transaction_id
        ));
    }
    store
        .acknowledge(&s.product_id, token)
        .await
        .map_err(|e| format!("acknowledge: {e}"))
}

#[cfg(test)]
mod tests {
    //! The suite on the `fake` driver; the recorded-payload runs of the `appstore` and `googleplay`
    //! drivers are in their own modules.

    use super::*;
    use crate::fake::{FakeAppStore, FakeGooglePlay};
    use crate::{AppNotification, AppTransaction, Subscription};
    use chrono::{Duration, Utc};
    use oxb_kernel_core::enums::StoreTransactionStatus;

    pub(crate) fn subscription(original: &str) -> Subscription {
        Subscription {
            product_id: "bp_premium_1m".into(),
            original_transaction_id: original.into(),
            transaction_id: format!("{original}-t"),
            environment: StoreEnvironment::Sandbox,
            account_token: String::new(),
            purchased_at: Utc::now(),
            expires_at: Utc::now() + Duration::days(30),
            auto_renew: true,
            status: StoreTransactionStatus::Active,
            grace_expires_at: None,
            revoked_at: None,
            is_trial: false,
            offer_type: None,
            payload: serde_json::Value::Null,
            linked_purchase_token: String::new(),
            acknowledged: false,
            pending: false,
        }
    }

    fn transaction(original: &str) -> AppTransaction {
        AppTransaction {
            transaction_id: format!("{original}-t"),
            original_transaction_id: original.into(),
            product_id: "bp_premium_1m".into(),
            app_account_token: String::new(),
            environment: StoreEnvironment::Sandbox,
            purchase_date: None,
            expires_date: None,
            revocation_date: None,
            offer_type: 0,
            offer_discount_type: String::new(),
            raw: serde_json::Value::Null,
        }
    }

    #[tokio::test]
    async fn app_store_rejects_garbage_on_fake() {
        assert_eq!(
            super::app_store_rejects_garbage(&FakeAppStore::new()).await,
            Ok(())
        );
    }

    #[tokio::test]
    async fn app_store_unknown_lookup_on_fake() {
        let s = FakeAppStore::new();
        assert_eq!(
            super::app_store_unknown_lookup_is_invalid(&s, "nope").await,
            Ok(())
        );
    }

    #[tokio::test]
    async fn app_store_verified_then_looked_up_on_fake() {
        let s = FakeAppStore::new();
        s.add_transaction("signed", transaction("orig-1"));
        s.set_subscription(subscription("orig-1"));
        assert_eq!(
            super::app_store_verified_then_looked_up(&s, "signed").await,
            Ok(())
        );
        // The cases report a store that disagrees.
        let s = FakeAppStore::new();
        s.add_transaction("signed", transaction("orig-1"));
        assert!(
            super::app_store_verified_then_looked_up(&s, "signed")
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn app_store_notification_garbage_is_not_accepted_on_fake() {
        let s = FakeAppStore::new();
        s.add_notification(
            "n",
            AppNotification {
                notification_uuid: "u".into(),
                r#type: "EXPIRED".into(),
                subtype: String::new(),
                signed_transaction_info: String::new(),
                signed_renewal_info: String::new(),
                raw: serde_json::Value::Null,
            },
        );
        assert!(s.verify_notification("n").await.is_ok());
        assert!(s.verify_notification("other").await.is_err());
    }

    #[tokio::test]
    async fn google_play_rejects_bad_push_on_fake() {
        let p = FakeGooglePlay::new("pkg");
        p.allow_push_token("good");
        assert_eq!(super::google_play_rejects_bad_push(&p).await, Ok(()));
        assert!(p.verify_push("Bearer good").await);
        assert!(p.verify_push("bearer  good").await);
    }

    #[tokio::test]
    async fn google_play_unknown_token_on_fake() {
        let p = FakeGooglePlay::new("pkg");
        assert_eq!(
            super::google_play_unknown_token_is_invalid(&p, "nope").await,
            Ok(())
        );
    }

    #[tokio::test]
    async fn google_play_subscription_keeps_token_on_fake() {
        let p = FakeGooglePlay::new("pkg");
        p.set_subscription("tok", subscription("tok"));
        assert_eq!(
            super::google_play_subscription_keeps_token(&p, "tok").await,
            Ok(())
        );
    }
}
