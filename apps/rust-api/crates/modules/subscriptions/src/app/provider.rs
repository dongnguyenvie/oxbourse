//! What other modules read of subscriptions (ENG-583), adapted in `oxb_app::adapters`: the plan of a
//! member, paid members among ids, the data export (ACC-141), the admin member section and the
//! dashboard metrics (ADM-40).

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{AdminMetric, Entitlement, SubscriptionTier};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::Db;
use oxb_mod_subscriptions_port::{AdminSubscription, SubscriptionsExport};

use super::{Entitlements, Repository};

/// One dashboard aggregate: empty `dimensions` is the metric's total.
#[derive(Debug, Clone, PartialEq)]
pub struct MetricRow {
    pub metric: AdminMetric,
    pub dimensions: BTreeMap<String, String>,
    pub value: f64,
}

/// The read side of the module, built by `oxb_mod_subscriptions::provider`.
pub struct SubscriptionsProvider {
    db: Db,
    clock: Arc<dyn Clock>,
    repo: Arc<dyn Repository>,
    ent: Arc<Entitlements>,
}

impl SubscriptionsProvider {
    pub(crate) fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        repo: Arc<dyn Repository>,
        ent: Arc<Entitlements>,
    ) -> Self {
        Self {
            db,
            clock,
            repo,
            ent,
        }
    }

    /// The member's plan (SUB-18), cached.
    pub async fn plan_of(&self, user_id: &str) -> Result<SubscriptionTier, AppError> {
        self.ent.plan_of(self.db.conn(), user_id).await
    }

    /// Whether the member's plan has feature `f`.
    pub async fn has(&self, user_id: &str, f: Entitlement) -> Result<bool, AppError> {
        self.ent.has(self.db.conn(), user_id, f).await
    }

    /// The members among `ids` on a paid plan, of `tier` when given.
    pub async fn paid_among(
        &self,
        ids: &[String],
        tier: Option<SubscriptionTier>,
    ) -> Result<Vec<String>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self
            .repo
            .paid_among(
                self.db.conn(),
                ids,
                tier.map(SubscriptionTier::as_str),
                self.clock.now(),
            )
            .await?)
    }

    /// The `subscriptions` file of the data export.
    pub async fn export(&self, user_id: &str) -> Result<SubscriptionsExport, AppError> {
        Ok(self.repo.export(self.db.conn(), user_id).await?)
    }

    /// The `subscription` section of the admin member page.
    pub async fn admin_section(&self, user_id: &str) -> Result<AdminSubscription, AppError> {
        let e = self
            .repo
            .current_entitlement(self.db.conn(), user_id, None, self.clock.now())
            .await?;
        Ok(match e {
            None => AdminSubscription {
                tier: SubscriptionTier::Free.as_str().to_string(),
                expires_at: None,
                status: None,
            },
            Some(e) => AdminSubscription {
                tier: e.plan,
                expires_at: Some(e.expires_at),
                status: Some(e.status),
            },
        })
    }

    /// The metrics the module owns.
    pub fn metrics(&self) -> Vec<AdminMetric> {
        vec![AdminMetric::ActiveSubscriptions, AdminMetric::Revenue]
    }

    /// ACTIVE_SUBSCRIPTIONS at the day's end (total first, then per plan) and REVENUE of the
    /// production purchases of the day per store and currency.
    pub async fn compute_metrics(
        &self,
        date: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<MetricRow>, AppError> {
        let plans = self.repo.active_subscriptions(self.db.conn(), end).await?;
        let total: i64 = plans.iter().map(|p| p.value).sum();
        let mut out = vec![MetricRow {
            metric: AdminMetric::ActiveSubscriptions,
            dimensions: BTreeMap::new(),
            value: total as f64,
        }];
        out.extend(plans.into_iter().map(|p| MetricRow {
            metric: AdminMetric::ActiveSubscriptions,
            dimensions: BTreeMap::from([("plan".to_string(), p.plan)]),
            value: p.value as f64,
        }));
        let mut unpriced = 0;
        for r in self.repo.revenue(self.db.conn(), start, end).await? {
            let (Some(currency), Some(value)) = (r.currency, r.value) else {
                unpriced += r.count;
                continue;
            };
            out.push(MetricRow {
                metric: AdminMetric::Revenue,
                dimensions: BTreeMap::from([
                    ("store".to_string(), r.store),
                    ("currency".to_string(), currency),
                ]),
                value,
            });
        }
        if unpriced > 0 {
            tracing::warn!(
                date,
                count = unpriced,
                "subscriptions: revenue skipped transactions without a price"
            );
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use oxb_kernel_core::enums::{AdminMetric, SubscriptionTier};

    use super::MetricRow;
    use crate::app::PlanCount;
    use crate::app::RevenueRow;
    use crate::app::testing::*;

    fn row(metric: AdminMetric, dim: &[(&str, &str)], value: f64) -> MetricRow {
        MetricRow {
            metric,
            dimensions: dim
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            value,
        }
    }

    #[tokio::test]
    async fn compute_metrics() {
        let h = Harness::new();
        let p = h.provider();
        assert_eq!(
            p.metrics(),
            [AdminMetric::ActiveSubscriptions, AdminMetric::Revenue]
        );
        // Nothing: a zero total only.
        let rows = p
            .compute_metrics("2026-11-08", h.now(), h.now())
            .await
            .unwrap();
        assert_eq!(rows, [row(AdminMetric::ActiveSubscriptions, &[], 0.0)]);
        {
            let mut s = h.repo.state();
            s.plan_counts = vec![
                PlanCount {
                    plan: "PREMIUM".into(),
                    value: 3,
                },
                PlanCount {
                    plan: "PLUS".into(),
                    value: 2,
                },
            ];
            s.revenue = vec![
                RevenueRow {
                    store: "APP_STORE".into(),
                    currency: Some("USD".into()),
                    value: Some(19.5),
                    count: 2,
                },
                RevenueRow {
                    store: "PLAY_STORE".into(),
                    currency: Some("VND".into()),
                    value: Some(250000.0),
                    count: 1,
                },
                // No price in the payload: skipped.
                RevenueRow {
                    store: "APP_STORE".into(),
                    currency: None,
                    value: None,
                    count: 4,
                },
                RevenueRow {
                    store: "APP_STORE".into(),
                    currency: Some("EUR".into()),
                    value: None,
                    count: 1,
                },
            ];
        }
        let rows = p
            .compute_metrics("2026-11-08", h.now(), h.now())
            .await
            .unwrap();
        assert_eq!(
            rows,
            [
                row(AdminMetric::ActiveSubscriptions, &[], 5.0),
                row(
                    AdminMetric::ActiveSubscriptions,
                    &[("plan", "PREMIUM")],
                    3.0
                ),
                row(AdminMetric::ActiveSubscriptions, &[("plan", "PLUS")], 2.0),
                row(
                    AdminMetric::Revenue,
                    &[("store", "APP_STORE"), ("currency", "USD")],
                    19.5
                ),
                row(
                    AdminMetric::Revenue,
                    &[("store", "PLAY_STORE"), ("currency", "VND")],
                    250000.0
                ),
            ]
        );
    }

    #[tokio::test]
    async fn admin_section_export() {
        let h = Harness::new();
        let p = h.provider();
        let u = h.user();
        // FREE with nulls.
        let s = p.admin_section(&u).await.unwrap();
        assert_eq!(s.tier, "FREE");
        assert!(s.expires_at.is_none() && s.status.is_none());
        let empty = p.export(&u).await.unwrap();
        assert!(empty.transactions.is_empty() && empty.entitlements.is_empty());
        // Its plan, expiry and status.
        let end = h.now() + Duration::days(9);
        let newer = h.seed(&u, "APP_STORE", "o-new", "ACTIVE", end);
        let older = h.seed(
            &u,
            "PLAY_STORE",
            "o-old",
            "EXPIRED",
            h.now() - Duration::days(40),
        );
        {
            let mut s = h.repo.state();
            for (t, days) in [(&newer, 1), (&older, 60)] {
                let at = h.now() - Duration::days(days);
                s.txs
                    .iter_mut()
                    .find(|x| x.id == t.id)
                    .unwrap()
                    .purchased_at = at;
                s.ents
                    .iter_mut()
                    .find(|e| e.transaction_id.as_deref() == Some(t.id.as_str()))
                    .unwrap()
                    .starts_at = at;
            }
        }
        let s = p.admin_section(&u).await.unwrap();
        assert_eq!(s.tier, "PREMIUM");
        assert_eq!(s.expires_at, Some(end));
        assert_eq!(s.status.as_deref(), Some("ACTIVE"));
        // Oldest first.
        let ex = p.export(&u).await.unwrap();
        let stores: Vec<_> = ex.transactions.iter().map(|t| t.store.as_str()).collect();
        assert_eq!(stores, ["PLAY_STORE", "APP_STORE"]);
        assert_eq!(ex.entitlements.len(), 2);
        assert!(ex.entitlements[0].starts_at < ex.entitlements[1].starts_at);
        // Plan and feature reads.
        assert_eq!(p.plan_of(&u).await.unwrap(), SubscriptionTier::Premium);
        assert!(
            !p.has(&h.user(), oxb_kernel_core::enums::Entitlement::Premium)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn paid_among() {
        let h = Harness::new();
        let p = h.provider();
        let (a, b, c) = (h.user(), h.user(), h.user());
        h.seed(&a, "APP_STORE", "o1", "ACTIVE", h.now() + Duration::days(1));
        h.seed(
            &b,
            "APP_STORE",
            "o2",
            "EXPIRED",
            h.now() - Duration::days(1),
        );
        assert!(p.paid_among(&[], None).await.unwrap().is_empty());
        let ids = [a.clone(), b.clone(), c.clone()];
        assert_eq!(
            p.paid_among(&ids, None).await.unwrap(),
            std::slice::from_ref(&a)
        );
        assert_eq!(
            p.paid_among(&ids, Some(SubscriptionTier::Premium))
                .await
                .unwrap(),
            std::slice::from_ref(&a)
        );
        assert!(
            p.paid_among(&ids, Some(SubscriptionTier::Free))
                .await
                .unwrap()
                .is_empty()
        );
        assert!(p.paid_among(&[b, c], None).await.unwrap().is_empty());
    }
}
