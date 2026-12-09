//! A member's plan (SUB-17, SUB-18): computed from the current entitlements, cached five minutes,
//! invalidated after every change; a change of FREE to paid or back publishes
//! `subscriptions.started` / `subscriptions.ended`.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use oxb_infra_cache::Cache;
use oxb_infra_events::{Publisher, PublisherExt};
use oxb_infra_observability::Analytics;
use oxb_kernel_core::enums::{Entitlement, SubscriptionTier};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Tx};
use oxb_mod_subscriptions_port::{ENDED, STARTED, SubscriptionEvent};
use serde::{Deserialize, Serialize};

use super::Repository;
use crate::domain::catalog;
use crate::domain::constants::{ENTITLEMENT_CACHE_PREFIX, ENTITLEMENT_CACHE_TTL};

/// The cached plan: valid while `until` (the first end of a current entitlement) is ahead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct CachedPlan {
    plan: String,
    until: Option<DateTime<Utc>>,
}

/// The plan service, shared by the use cases and the provider.
pub struct Entitlements {
    pub(crate) repo: Arc<dyn Repository>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) cache: Arc<dyn Cache>,
    pub(crate) events: Arc<dyn Publisher>,
    pub(crate) analytics: Arc<dyn Analytics>,
}

fn key(user_id: &str) -> String {
    format!("{ENTITLEMENT_CACHE_PREFIX}{user_id}")
}

impl Entitlements {
    /// Binds the service.
    pub fn new(
        repo: Arc<dyn Repository>,
        clock: Arc<dyn Clock>,
        cache: Arc<dyn Cache>,
        events: Arc<dyn Publisher>,
        analytics: Arc<dyn Analytics>,
    ) -> Self {
        Self {
            repo,
            clock,
            cache,
            events,
            analytics,
        }
    }

    /// The member's plan, from the cache when it is still valid.
    pub async fn plan_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<SubscriptionTier, AppError> {
        let now = self.clock.now();
        if let Ok(Some(raw)) = self.cache.get(&key(user_id)).await
            && let Ok(c) = serde_json::from_slice::<CachedPlan>(&raw)
            && c.until.is_none_or(|u| u > now)
        {
            return Ok(catalog::tier(&c.plan));
        }
        let c = self.compute(conn, user_id, now).await?;
        match serde_json::to_vec(&c) {
            Ok(raw) => {
                if let Err(e) = self
                    .cache
                    .set(&key(user_id), &raw, ENTITLEMENT_CACHE_TTL)
                    .await
                {
                    tracing::warn!(err = %e, "subscriptions: plan not cached");
                }
            }
            Err(e) => tracing::warn!(err = %e, "subscriptions: plan not cached"),
        }
        Ok(catalog::tier(&c.plan))
    }

    /// The member's plan, never from the cache.
    pub async fn plan_from_database(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<SubscriptionTier, AppError> {
        let c = self.compute(conn, user_id, self.clock.now()).await?;
        Ok(catalog::tier(&c.plan))
    }

    /// The member's plan as of `at`, never from the cache: the plan the member had just before
    /// an entitlement ran past its end (the expiry sweep reads it before ending that entitlement).
    pub async fn plan_as_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        at: DateTime<Utc>,
    ) -> Result<SubscriptionTier, AppError> {
        let c = self.compute(conn, user_id, at).await?;
        Ok(catalog::tier(&c.plan))
    }

    /// Whether the member's plan has feature `f`.
    pub async fn has(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        f: Entitlement,
    ) -> Result<bool, AppError> {
        let plan = self.plan_of(conn, user_id).await?;
        Ok(catalog::features(plan).contains(&f))
    }

    /// Drops the cached plan.
    pub async fn invalidate(&self, user_id: &str) {
        invalidate(self.cache.as_ref(), user_id).await;
    }

    async fn compute(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<CachedPlan, AppError> {
        let rows = self.repo.current_plans(conn, user_id, now).await?;
        let mut best = CachedPlan {
            plan: SubscriptionTier::Free.as_str().to_string(),
            until: None,
        };
        for r in rows {
            if catalog::rank(&r.plan) > catalog::rank(&best.plan) {
                best.plan = r.plan;
            }
            if best.until.is_none_or(|u| r.expires_at < u) {
                best.until = Some(r.expires_at);
            }
        }
        Ok(best)
    }

    /// Run in the transaction of a change: drops the cache after commit and, when the member went
    /// FREE to paid or back, publishes the event and captures the analytics event after commit.
    pub(crate) async fn after_change(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        before: SubscriptionTier,
        product_id: Option<String>,
        store: Option<String>,
    ) -> Result<(), AppError> {
        let cache = self.cache.clone();
        let uid = user_id.to_string();
        tx.after_commit(async move { invalidate(cache.as_ref(), &uid).await });
        let after = self.plan_from_database(tx.conn(), user_id).await?;
        let free = SubscriptionTier::Free;
        let (plan, event, topic) = if before == free && after != free {
            (after, "subscription_started", STARTED)
        } else if before != free && after == free {
            (before, "subscription_ended", ENDED)
        } else {
            return Ok(());
        };
        let mut props = serde_json::Map::new();
        props.insert("plan".into(), plan.as_str().into());
        props.insert("store".into(), or_unknown(store.as_deref()).into());
        props.insert(
            "product_id".into(),
            or_unknown(product_id.as_deref()).into(),
        );
        let analytics = self.analytics.clone();
        let uid = user_id.to_string();
        tx.after_commit(async move { analytics.capture(&uid, event, props) });
        let ev = SubscriptionEvent {
            user_id: user_id.to_string(),
            plan: plan.as_str().to_string(),
            product_id,
            store,
        };
        self.events
            .publish_json(tx, topic, &ev)
            .await
            .map_err(AppError::internal)
    }
}

async fn invalidate(cache: &dyn Cache, user_id: &str) {
    if let Err(e) = cache.delete(&[&key(user_id)]).await {
        tracing::warn!(user = user_id, err = %e, "subscriptions: plan cache not dropped");
    }
}

fn or_unknown(s: Option<&str>) -> &str {
    s.unwrap_or("unknown")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use oxb_infra_cache::Cache;
    use oxb_kernel_core::enums::SubscriptionTier;
    use oxb_mod_subscriptions_port::{ENDED, STARTED, SubscriptionEvent};

    use super::key;
    use crate::app::testing::*;

    fn hours(n: i64) -> chrono::Duration {
        chrono::Duration::hours(n)
    }

    #[tokio::test]
    async fn plan_of_cache() {
        let h = Harness::new();
        let u = h.user();
        assert_eq!(
            h.ent.plan_of(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Free
        );
        h.cache.delete(&[&key(&u)]).await.unwrap();
        // The best plan of the current entitlements; the cache lasts until the first end.
        h.seed(&u, "APP_STORE", "o1", "ACTIVE", h.now() + hours(1));
        h.seed(&u, "PLAY_STORE", "o2", "GRACE", h.now() + hours(2));
        h.seed(&u, "APP_STORE", "o3", "EXPIRED", h.now() + hours(5));
        assert_eq!(
            h.ent.plan_of(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Premium
        );
        let raw = h.cache.get(&key(&u)).await.unwrap().unwrap();
        let cached: super::CachedPlan = serde_json::from_slice(&raw).unwrap();
        assert_eq!(cached.plan, "PREMIUM");
        assert_eq!(cached.until, Some(h.now() + hours(1)));
        // Served from the cache while the first end is ahead, even when the rows are gone.
        h.repo.state().ents.clear();
        h.clock.advance(Duration::from_secs(30 * 60));
        assert_eq!(
            h.ent.plan_of(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Premium
        );
        // Recomputed after it.
        h.clock.advance(Duration::from_secs(31 * 60));
        assert_eq!(
            h.ent.plan_of(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Free
        );
        // `plan_from_database` never reads the cache.
        h.seed(&u, "APP_STORE", "o4", "ACTIVE", h.now() + hours(1));
        assert_eq!(
            h.ent.plan_of(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Free
        );
        assert_eq!(
            h.ent.plan_from_database(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Premium
        );
        // `has` follows the plan.
        h.ent.invalidate(&u).await;
        assert!(
            h.ent
                .has(
                    h.db.conn(),
                    &u,
                    oxb_kernel_core::enums::Entitlement::Premium
                )
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn plan_of_cache_failure_still_answers() {
        let Some(h) = Harness::with_cache(std::sync::Arc::new(BrokenCache)) else {
            return;
        };
        let u = h.user();
        assert_eq!(
            h.ent.plan_of(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Free
        );
        h.seed(&u, "APP_STORE", "o1", "ACTIVE", h.now() + hours(1));
        assert_eq!(
            h.ent.plan_of(h.db.conn(), &u).await.unwrap(),
            SubscriptionTier::Premium
        );
        // A failed drop after commit is logged, not raised.
        h.ent.invalidate(&u).await;
    }

    #[tokio::test]
    async fn after_change_events() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        let free = SubscriptionTier::Free;
        let premium = SubscriptionTier::Premium;
        let after = |before: SubscriptionTier| {
            let (h, u) = (&h, u.clone());
            async move {
                let mut tx = h.db.begin().await.unwrap();
                h.ent
                    .after_change(
                        &mut tx,
                        &u,
                        before,
                        Some("bp_premium_1m".into()),
                        Some("APP_STORE".into()),
                    )
                    .await
                    .unwrap();
                tx
            }
        };
        // FREE to FREE and PREMIUM to PREMIUM change nothing.
        after(free).await.commit().await.unwrap();
        h.seed(&u, "APP_STORE", "o1", "ACTIVE", h.now() + hours(1));
        after(premium).await.commit().await.unwrap();
        assert!(h.events.topics().is_empty());
        // The plan was gained: FREE to PREMIUM. Nothing runs before the commit.
        h.cache.set(&key(&u), b"x", Duration::ZERO).await.unwrap();
        let tx = after(free).await;
        assert!(h.analytics.0.lock().unwrap().is_empty());
        tx.commit().await.unwrap();
        settle().await;
        assert_eq!(h.events.topics(), [STARTED]);
        let ev: SubscriptionEvent =
            serde_json::from_value(h.events.0.lock().unwrap()[0].1.clone()).unwrap();
        assert_eq!(
            ev,
            SubscriptionEvent {
                user_id: u.clone(),
                plan: "PREMIUM".into(),
                product_id: Some("bp_premium_1m".into()),
                store: Some("APP_STORE".into()),
            }
        );
        {
            let a = h.analytics.0.lock().unwrap();
            assert_eq!(
                (a[0].0.as_str(), a[0].1.as_str()),
                (u.as_str(), "subscription_started")
            );
            assert_eq!(a[0].2["plan"], "PREMIUM");
            assert_eq!(a[0].2["store"], "APP_STORE");
        }
        assert!(h.cache.get(&key(&u)).await.unwrap().is_none());
        // The plan was lost: PREMIUM to FREE reports the plan lost.
        h.repo.state().ents.clear();
        after(premium).await.commit().await.unwrap();
        settle().await;
        assert_eq!(h.events.topics(), [STARTED, ENDED]);
        let ev: SubscriptionEvent =
            serde_json::from_value(h.events.0.lock().unwrap()[1].1.clone()).unwrap();
        assert_eq!(ev.plan, "PREMIUM");
        assert_eq!(h.analytics.0.lock().unwrap()[1].1, "subscription_ended");
    }
}
