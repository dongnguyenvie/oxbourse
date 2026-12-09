//! The `fake` driver: in-memory App Store and Google Play answering the purchases a test or a dev
//! setup configured. A signed payload is an opaque key of the configured transactions and
//! notifications; anything not configured is [`StoreError::Invalid`], and a store set
//! unavailable answers [`StoreError::Unavailable`] like an unconfigured driver.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};

use async_trait::async_trait;
use oxb_kernel_core::enums::StoreEnvironment;

use crate::{
    AppNotification, AppStore, AppTransaction, GooglePlay, PlayProduct, Result, StoreError,
    Subscription,
};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct AppState {
    unavailable: bool,
    transactions: HashMap<String, AppTransaction>,
    notifications: HashMap<String, AppNotification>,
    subscriptions: HashMap<String, Subscription>,
}

/// In-memory [`AppStore`].
#[derive(Default)]
pub struct FakeAppStore {
    state: Mutex<AppState>,
}

impl FakeAppStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// `signed` verifies to `t`.
    pub fn add_transaction(&self, signed: impl Into<String>, t: AppTransaction) {
        lock(&self.state).transactions.insert(signed.into(), t);
    }

    /// `signed_payload` verifies to `n`.
    pub fn add_notification(&self, signed_payload: impl Into<String>, n: AppNotification) {
        lock(&self.state)
            .notifications
            .insert(signed_payload.into(), n);
    }

    /// The store reports `s` for its original transaction id (`current_state`, `lookup`).
    pub fn set_subscription(&self, s: Subscription) {
        lock(&self.state)
            .subscriptions
            .insert(s.original_transaction_id.clone(), s);
    }

    /// Every call answers Unavailable while set (an outage, or no credentials).
    pub fn set_unavailable(&self, unavailable: bool) {
        lock(&self.state).unavailable = unavailable;
    }

    fn state(&self) -> Result<MutexGuard<'_, AppState>> {
        let s = lock(&self.state);
        if s.unavailable {
            return Err(StoreError::Unavailable);
        }
        Ok(s)
    }
}

#[async_trait]
impl AppStore for FakeAppStore {
    async fn verify_transaction(&self, signed: &str) -> Result<AppTransaction> {
        self.state()?
            .transactions
            .get(signed)
            .cloned()
            .ok_or(StoreError::Invalid)
    }

    async fn verify_notification(&self, signed_payload: &str) -> Result<AppNotification> {
        self.state()?
            .notifications
            .get(signed_payload)
            .cloned()
            .ok_or(StoreError::Invalid)
    }

    async fn current_state(
        &self,
        t: &AppTransaction,
        _signed_renewal: &str,
    ) -> Result<Subscription> {
        let original = if t.original_transaction_id.is_empty() {
            &t.transaction_id
        } else {
            &t.original_transaction_id
        };
        if original.is_empty() {
            return Err(StoreError::Invalid);
        }
        self.lookup(original, t.environment).await
    }

    async fn lookup(
        &self,
        original_transaction_id: &str,
        env: StoreEnvironment,
    ) -> Result<Subscription> {
        self.state()?
            .subscriptions
            .get(original_transaction_id)
            .filter(|s| s.environment == env)
            .cloned()
            .ok_or(StoreError::Invalid)
    }
}

#[derive(Default)]
struct PlayState {
    unavailable: bool,
    push_tokens: HashSet<String>,
    subscriptions: HashMap<String, Subscription>,
    products: HashMap<(String, String), PlayProduct>,
    acknowledged: HashSet<(String, String)>,
}

/// In-memory [`GooglePlay`].
pub struct FakeGooglePlay {
    package_name: String,
    state: Mutex<PlayState>,
}

impl FakeGooglePlay {
    pub fn new(package_name: impl Into<String>) -> Self {
        Self {
            package_name: package_name.into(),
            state: Mutex::new(PlayState::default()),
        }
    }

    /// `Bearer <token>` passes `verify_push`.
    pub fn allow_push_token(&self, token: impl Into<String>) {
        lock(&self.state).push_tokens.insert(token.into());
    }

    /// Play reports `s` for `purchase_token`.
    pub fn set_subscription(&self, purchase_token: impl Into<String>, s: Subscription) {
        lock(&self.state)
            .subscriptions
            .insert(purchase_token.into(), s);
    }

    /// Play reports `p` for the one-time product purchase.
    pub fn set_product(
        &self,
        product_id: impl Into<String>,
        purchase_token: impl Into<String>,
        p: PlayProduct,
    ) {
        lock(&self.state)
            .products
            .insert((product_id.into(), purchase_token.into()), p);
    }

    /// Whether `acknowledge` was called for the purchase.
    pub fn is_acknowledged(&self, product_id: &str, purchase_token: &str) -> bool {
        lock(&self.state)
            .acknowledged
            .contains(&(product_id.to_owned(), purchase_token.to_owned()))
    }

    /// Every store call answers Unavailable while set.
    pub fn set_unavailable(&self, unavailable: bool) {
        lock(&self.state).unavailable = unavailable;
    }

    fn state(&self) -> Result<MutexGuard<'_, PlayState>> {
        let s = lock(&self.state);
        if s.unavailable {
            return Err(StoreError::Unavailable);
        }
        Ok(s)
    }
}

#[async_trait]
impl GooglePlay for FakeGooglePlay {
    fn package_name(&self) -> &str {
        &self.package_name
    }

    async fn verify_push(&self, authorization: &str) -> bool {
        let Some((scheme, token)) = authorization.split_once(char::is_whitespace) else {
            return false;
        };
        scheme.eq_ignore_ascii_case("bearer")
            && lock(&self.state).push_tokens.contains(token.trim())
    }

    async fn subscription(&self, purchase_token: &str) -> Result<Subscription> {
        self.state()?
            .subscriptions
            .get(purchase_token)
            .cloned()
            .ok_or(StoreError::Invalid)
    }

    async fn product(&self, product_id: &str, purchase_token: &str) -> Result<PlayProduct> {
        self.state()?
            .products
            .get(&(product_id.to_owned(), purchase_token.to_owned()))
            .cloned()
            .ok_or(StoreError::Invalid)
    }

    async fn acknowledge(&self, product_id: &str, purchase_token: &str) -> Result<()> {
        let mut s = self.state()?;
        let key = (product_id.to_owned(), purchase_token.to_owned());
        let known = s.products.contains_key(&key)
            || s.subscriptions
                .get(purchase_token)
                .is_some_and(|sub| sub.product_id == product_id);
        if !known {
            return Err(StoreError::Invalid);
        }
        s.acknowledged.insert(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use oxb_kernel_core::enums::StoreTransactionStatus;

    fn sub(original: &str) -> Subscription {
        Subscription {
            product_id: "p".into(),
            original_transaction_id: original.into(),
            transaction_id: format!("{original}-t"),
            environment: StoreEnvironment::Sandbox,
            account_token: String::new(),
            purchased_at: Utc::now(),
            expires_at: Utc::now(),
            auto_renew: false,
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

    #[tokio::test]
    async fn fake_answers_configured() {
        let a = FakeAppStore::new();
        let t = AppTransaction {
            transaction_id: "t".into(),
            original_transaction_id: "o".into(),
            product_id: "p".into(),
            app_account_token: String::new(),
            environment: StoreEnvironment::Sandbox,
            purchase_date: None,
            expires_date: None,
            revocation_date: None,
            offer_type: 0,
            offer_discount_type: String::new(),
            raw: serde_json::Value::Null,
        };
        a.add_transaction("signed", t.clone());
        a.set_subscription(sub("o"));
        assert_eq!(a.verify_transaction("signed").await.unwrap(), t);
        assert_eq!(
            a.verify_transaction("other").await,
            Err(StoreError::Invalid)
        );
        // current_state looks the original transaction up in its environment only.
        assert_eq!(
            a.current_state(&t, "")
                .await
                .unwrap()
                .original_transaction_id,
            "o"
        );
        assert_eq!(
            a.lookup("o", StoreEnvironment::Production).await,
            Err(StoreError::Invalid)
        );
        a.set_unavailable(true);
        assert_eq!(
            a.verify_transaction("signed").await,
            Err(StoreError::Unavailable)
        );
        assert_eq!(
            a.lookup("o", StoreEnvironment::Sandbox).await,
            Err(StoreError::Unavailable)
        );
        a.set_unavailable(false);
        assert!(a.verify_transaction("signed").await.is_ok());

        let p = FakeGooglePlay::new("pkg");
        assert_eq!(p.package_name(), "pkg");
        p.set_subscription("tok", sub("tok"));
        assert!(p.subscription("tok").await.is_ok());
        assert!(!p.is_acknowledged("p", "tok"));
        p.acknowledge("p", "tok").await.unwrap();
        assert!(p.is_acknowledged("p", "tok"));
        assert_eq!(
            p.acknowledge("other", "tok").await,
            Err(StoreError::Invalid)
        );
        p.set_unavailable(true);
        assert_eq!(p.subscription("tok").await, Err(StoreError::Unavailable));
    }
}
