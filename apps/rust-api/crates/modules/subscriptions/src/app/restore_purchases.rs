//! `restorePurchases` (SUB-10): Settings > Restore purchases; purchases that fail or belong to
//! someone else are skipped.

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::SubscriptionStore;

use super::app_store::restore_each;
use super::{MySubscription, UseCases};

impl UseCases {
    /// `restorePurchases`: the signed transactions on the App Store, the purchase tokens on Play.
    pub async fn restore_purchases(
        &self,
        user_id: &str,
        store: SubscriptionStore,
        signed_transactions: &[String],
        purchase_tokens: &[String],
    ) -> Result<MySubscription, AppError> {
        match store {
            SubscriptionStore::AppStore => {
                restore_each(signed_transactions, |s| self.verify_app_store(user_id, s)).await?
            }
            SubscriptionStore::PlayStore => {
                restore_each(purchase_tokens, |t| self.verify_play(user_id, "", t)).await?
            }
        }
        self.my_subscription(user_id).await
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::SubscriptionStore as St;

    use crate::app::testing::*;

    #[tokio::test]
    async fn restore_purchases_cases() {
        let Some(h) = Harness::with_db() else { return };
        let (u, other) = (h.user(), h.user());
        // App Store: the member's transaction is restored, another member's is skipped.
        h.app_purchase("s1", h.subscription("o1", "bp_premium_1m", &u));
        h.app_purchase("s2", h.subscription("o2", "bp_premium_1m", &other));
        let s = h
            .cases
            .restore_purchases(&u, St::AppStore, &["s2".into(), "s1".into()], &[])
            .await
            .unwrap();
        assert_eq!(s.plan, "PREMIUM");
        assert_eq!(s.store.as_deref(), Some("APP_STORE"));
        assert!(h.repo.tx_of("APP_STORE", "o1").is_some());
        assert!(h.repo.tx_of("APP_STORE", "o2").is_none());
        // Play: the tokens, the same rules; the purchase is acknowledged.
        let (p, q) = (h.user(), h.user());
        h.play_purchase(h.subscription("t1", "bp_premium_6m", &p));
        h.play_purchase(h.subscription("t2", "bp_premium_1m", &q));
        let s = h
            .cases
            .restore_purchases(&p, St::PlayStore, &[], &["t2".into(), "t1".into()])
            .await
            .unwrap();
        assert_eq!(
            (s.plan.as_str(), s.store.as_deref()),
            ("PREMIUM", Some("PLAY_STORE"))
        );
        assert!(h.repo.tx_of("PLAY_STORE", "t2").is_none());
        assert!(h.play.is_acknowledged("bp_premium_6m", "t1"));
        // Nothing restored: the first failure is the answer; no items answer the plan.
        let e = h
            .cases
            .restore_purchases(&other, St::AppStore, &["s1".into()], &[])
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT);
        let nobody = h.user();
        let s = h
            .cases
            .restore_purchases(&nobody, St::AppStore, &[], &[])
            .await
            .unwrap();
        assert_eq!(s.plan, "FREE");
    }
}
