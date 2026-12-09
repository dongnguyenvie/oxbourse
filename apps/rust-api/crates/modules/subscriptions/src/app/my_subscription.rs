//! `mySubscription` (SUB-4, SUB-16): the plan, its status, renewal and the store's management link.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::{EntitlementSource, EntitlementStatus, SubscriptionTier};

use super::UseCases;
use crate::domain::constants::management_url;

/// The member's subscription as the API answers it.
#[derive(Debug, Clone, PartialEq)]
pub struct MySubscription {
    pub plan: String,
    pub status: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub will_renew: bool,
    pub store: Option<String>,
    pub management_url: Option<String>,
    pub is_trial: bool,
    pub source: Option<String>,
}

impl MySubscription {
    fn free(plan: SubscriptionTier) -> Self {
        Self {
            plan: plan.as_str().to_string(),
            status: None,
            expires_at: None,
            will_renew: false,
            store: None,
            management_url: None,
            is_trial: false,
            source: None,
        }
    }
}

impl UseCases {
    /// `mySubscription`.
    pub async fn my_subscription(&self, user_id: &str) -> Result<MySubscription, AppError> {
        let plan = self.ent.plan_of(self.db.conn(), user_id).await?;
        let free = MySubscription::free(plan);
        if plan == SubscriptionTier::Free {
            return Ok(free);
        }
        let Some(row) = self
            .repo
            .current_entitlement(
                self.db.conn(),
                user_id,
                Some(plan.as_str()),
                self.clock.now(),
            )
            .await?
        else {
            return Ok(free);
        };
        let Some(tid) = row.transaction_id.as_deref() else {
            return Ok(MySubscription {
                status: Some(row.status),
                expires_at: Some(row.expires_at),
                source: Some(row.source),
                ..free
            });
        };
        let Some(t) = self.repo.transaction_by_id(self.db.conn(), tid).await? else {
            return Ok(free);
        };
        let will_renew = t.auto_renew && row.status == EntitlementStatus::Active.as_str();
        Ok(MySubscription {
            status: Some(row.status),
            expires_at: Some(row.expires_at),
            will_renew,
            management_url: management_url(&t.store).map(str::to_string),
            store: Some(t.store),
            is_trial: t.is_trial,
            source: Some(EntitlementSource::Store.as_str().to_string()),
            ..free
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use crate::app::testing::*;

    #[tokio::test]
    async fn my_subscription_cases() {
        let h = Harness::new();
        let u = h.user();
        // FREE with nulls.
        let s = h.cases.my_subscription(&u).await.unwrap();
        assert_eq!(s.plan, "FREE");
        assert!(s.status.is_none() && s.expires_at.is_none() && s.store.is_none());
        assert!(s.management_url.is_none() && s.source.is_none());
        assert!(!s.will_renew && !s.is_trial);
        // PREMIUM from an App Store purchase.
        let end = h.now() + Duration::days(7);
        h.seed(&u, "APP_STORE", "o1", "ACTIVE", end);
        h.ent.invalidate(&u).await;
        let s = h.cases.my_subscription(&u).await.unwrap();
        assert_eq!(s.plan, "PREMIUM");
        assert_eq!(s.status.as_deref(), Some("ACTIVE"));
        assert_eq!(s.expires_at, Some(end));
        assert!(s.will_renew);
        assert_eq!(s.store.as_deref(), Some("APP_STORE"));
        assert_eq!(
            s.management_url.as_deref(),
            Some("https://apps.apple.com/account/subscriptions")
        );
        assert_eq!(s.source.as_deref(), Some("STORE"));
        assert!(!s.is_trial);
        // willRenew only while auto-renewing; isTrial from the purchase.
        {
            let mut st = h.repo.state();
            st.txs[0].auto_renew = false;
            st.txs[0].is_trial = true;
        }
        let s = h.cases.my_subscription(&u).await.unwrap();
        assert!(!s.will_renew && s.is_trial);
        // GRACE is not renewing even when auto-renew is on.
        let v = h.user();
        h.seed(&v, "PLAY_STORE", "t1", "GRACE", end);
        let s = h.cases.my_subscription(&v).await.unwrap();
        assert_eq!(
            (s.plan.as_str(), s.status.as_deref()),
            ("PREMIUM", Some("GRACE"))
        );
        assert!(!s.will_renew);
        assert_eq!(
            s.management_url.as_deref(),
            Some("https://play.google.com/store/account/subscriptions")
        );
    }
}
